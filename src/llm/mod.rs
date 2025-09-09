use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::env;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub json_schema: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub total_tokens: u32,
    pub cost_usd_estimate: f32,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    TextDelta(String),
    ToolCall { name: String, args: serde_json::Value, call_id: String },
    Completed(Usage),
    Error(String),
}

#[async_trait::async_trait]
pub trait LlmClient: Send + Sync {
    async fn list_models(&self) -> Result<Vec<String>>;
    async fn stream_response(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        tools: &[ToolDefinition],
        model: &str,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<StreamEvent>>;

    async fn submit_tool_result(
        &self,
        call_id: &str,
        result: serde_json::Value,
    ) -> Result<()>;
}

// Placeholder thin client to be implemented against OpenAI Responses API in M2.
pub struct OpenAiClient {
    client: reqwest::Client,
    base: String,
    api_key: Option<String>,
    offline: bool,
}

impl OpenAiClient {
    pub fn new() -> Self {
        let base = env::var("OPENAI_API_BASE").unwrap_or_else(|_| "https://api.openai.com/v1".into());
        let api_key = env::var("OPENAI_API_KEY").ok();
        let offline = env::var("GPT_SCRAPER_OFFLINE").ok().map(|v| v == "1" || v.to_lowercase() == "true").unwrap_or(false) || api_key.is_none();
        let client = reqwest::Client::builder().build().expect("http client");
        Self { client, base, api_key, offline }
    }
}

#[async_trait::async_trait]
impl LlmClient for OpenAiClient {
    async fn list_models(&self) -> Result<Vec<String>> {
        if self.offline {
            return Ok(vec!["gpt-5".into(), "gpt-4o".into(), "o3".into()]);
        }
        let url = format!("{}/models", self.base);
        let resp = self.client.get(url).bearer_auth(self.api_key.as_ref().unwrap()).send().await?;
        if !resp.status().is_success() {
            return Ok(vec!["gpt-5".into(), "gpt-4o".into(), "o3".into()]);
        }
        let v: serde_json::Value = resp.json().await?;
        let mut out = Vec::new();
        if let Some(arr) = v.get("data").and_then(|d| d.as_array()) {
            for m in arr {
                if let Some(id) = m.get("id").and_then(|x| x.as_str()) { out.push(id.to_string()); }
            }
        }
        if out.is_empty() { out = vec!["gpt-5".into(), "gpt-4o".into(), "o3".into()]; }
        Ok(out)
    }

    async fn stream_response(
        &self,
        system_prompt: &str,
        user_prompt: &str,
        _tools: &[ToolDefinition],
        model: &str,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<StreamEvent>> {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        if self.offline {
            let _ = tx.send(StreamEvent::TextDelta("[mock stream]".into()));
            let _ = tx.send(StreamEvent::Completed(Usage { input_tokens: 1, output_tokens: 2, total_tokens: 3, cost_usd_estimate: 0.0 }));
            return Ok(rx);
        }
        let url = format!("{}/responses", self.base);
        let body = serde_json::json!({
            "model": model,
            "input": [
                {"role":"system","content":[{"type":"text","text": system_prompt}]},
                {"role":"user","content":[{"type":"text","text": user_prompt}]}
            ],
            "stream": true
        });
        let req = self.client.post(url).bearer_auth(self.api_key.as_ref().unwrap()).header("Accept", "text/event-stream").json(&body);
        let resp = req.send().await?;
        let mut stream = resp.bytes_stream();
        tokio::spawn(async move {
            use futures_util::StreamExt;
            let mut buf = String::new();
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        let s = String::from_utf8_lossy(&bytes);
                        buf.push_str(&s);
                        // process complete lines
                        while let Some(idx) = buf.find('\n') {
                            let line = buf[..idx].to_string();
                            buf = buf[idx+1..].to_string();
                            if line.starts_with(":") || line.is_empty() { continue; }
                            if line.starts_with("data:") {
                                let data = line[5..].trim();
                                if data == "[DONE]" { let _ = tx.send(StreamEvent::Completed(Usage { input_tokens: 0, output_tokens: 0, total_tokens: 0, cost_usd_estimate: 0.0 })); break; }
                                if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                                    // Try OpenAI Responses event shapes
                                    if let Some(ev) = v.get("type").and_then(|x| x.as_str()) {
                                        match ev {
                                            "response.output_text.delta" => {
                                                if let Some(delta) = v.get("delta").and_then(|x| x.as_str()) { let _ = tx.send(StreamEvent::TextDelta(delta.to_string())); }
                                            }
                                            "response.completed" => {
                                                let usage = v.get("response").and_then(|r| r.get("usage")).cloned().unwrap_or(serde_json::json!({}));
                                                let usage = Usage {
                                                    input_tokens: usage.get("input_tokens").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                                                    output_tokens: usage.get("output_tokens").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                                                    total_tokens: usage.get("total_tokens").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
                                                    cost_usd_estimate: 0.0,
                                                };
                                                let _ = tx.send(StreamEvent::Completed(usage));
                                            }
                                            "response.error" => {
                                                let msg = v.get("error").and_then(|e| e.get("message")).and_then(|x| x.as_str()).unwrap_or("error").to_string();
                                                let _ = tx.send(StreamEvent::Error(msg));
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Err(e) => { let _ = tx.send(StreamEvent::Error(e.to_string())); break; }
                }
            }
        });
        Ok(rx)
    }

    async fn submit_tool_result(&self, _call_id: &str, _result: serde_json::Value) -> Result<()> {
        Ok(())
    }
}

