use anyhow::Result;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};

use crate::io::SourceRef;
use crate::llm::{LlmClient, StreamEvent, ToolDefinition, Usage};
use crate::tools;

#[derive(Debug, Clone)]
pub struct ConversationConfig {
    pub model: String,
    pub research: bool,
}

#[derive(Debug, Clone)]
pub enum UiEvent {
    TextDelta(String),
    Completed { usage: Usage, sources: Vec<SourceRef> },
    Error(String),
}

fn tool_schema_defs() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            name: "web_search".into(),
            description: "Find recent, relevant URLs for a query.".into(),
            json_schema: serde_json::json!({
                "type": "object",
                "properties": {
                    "query": {"type":"string"},
                    "max_results": {"type":"integer","minimum":1,"maximum":10}
                },
                "required": ["query"],
            }),
        },
        ToolDefinition {
            name: "web_fetch".into(),
            description: "Fetch a URL and return readable text (robots-respecting).".into(),
            json_schema: serde_json::json!({
                "type": "object",
                "properties": {"url": {"type":"string","format":"uri"}},
                "required": ["url"],
            }),
        },
        ToolDefinition {
            name: "calculator".into(),
            description: "Evaluate a mathematical expression safely.".into(),
            json_schema: serde_json::json!({
                "type": "object",
                "properties": {"expression": {"type":"string"}},
                "required": ["expression"],
            }),
        },
    ]
}

pub async fn start_conversation(
    client: std::sync::Arc<dyn LlmClient>,
    system_prompt: String,
    user_prompt: String,
    cfg: ConversationConfig,
) -> Result<UnboundedReceiver<UiEvent>> {
    let tools_enabled = if cfg.research { tool_schema_defs() } else { vec![] };

    let rx = client
        .stream_response(&system_prompt, &user_prompt, &tools_enabled, &cfg.model)
        .await?;

    let (ui_tx, ui_rx) = unbounded_channel();
    tokio::spawn(conversation_loop(client, rx, ui_tx));
    Ok(ui_rx)
}

pub async fn run_to_completion(
    client: std::sync::Arc<dyn LlmClient>,
    system_prompt: String,
    user_prompt: String,
    cfg: ConversationConfig,
) -> Result<(String, Vec<SourceRef>, Usage)> {
    let mut rx = start_conversation(client, system_prompt, user_prompt, cfg).await?;
    let mut text = String::new();
    let mut sources: Vec<SourceRef> = Vec::new();
    let mut usage: Option<Usage> = None;
    while let Some(evt) = rx.recv().await {
        match evt {
            UiEvent::TextDelta(d) => text.push_str(&d),
            UiEvent::Completed { usage: u, sources: s } => { usage = Some(u); sources = s; break; }
            UiEvent::Error(e) => { return Err(anyhow::anyhow!(e)); }
        }
    }
    let usage = usage.unwrap_or(Usage { input_tokens: 0, output_tokens: 0, total_tokens: 0, cost_usd_estimate: 0.0 });
    Ok((text, sources, usage))
}

async fn conversation_loop(
    client: std::sync::Arc<dyn LlmClient>,
    mut rx: UnboundedReceiver<StreamEvent>,
    ui_tx: UnboundedSender<UiEvent>,
) {
    let mut sources: Vec<SourceRef> = Vec::new();
    while let Some(evt) = rx.recv().await {
        match evt {
            StreamEvent::TextDelta(d) => {
                let _ = ui_tx.send(UiEvent::TextDelta(d));
            }
            StreamEvent::ToolCall { name, args, call_id } => {
                match tools::execute_tool(&name, args).await {
                    Ok(res) => {
                        // capture sources when web_fetch returns
                        if res.name == "web_fetch" {
                            if let Ok(page) = serde_json::from_value::<crate::tools::fetch::Page>(res.result.clone()) {
                                // naive quote as first 120 chars
                                let quote = page.text.chars().take(120).collect::<String>();
                                sources.push(SourceRef { title: page.title, url: page.url, quote });
                            }
                        }
                        let _ = client.submit_tool_result(&call_id, res.result).await;
                    }
                    Err(err) => {
                        let _ = ui_tx.send(UiEvent::Error(format!("tool {name} error: {err}")));
                        let _ = client
                            .submit_tool_result(&call_id, serde_json::json!({"error": err.to_string()}))
                            .await;
                    }
                }
            }
            StreamEvent::Completed(usage) => {
                let _ = ui_tx.send(UiEvent::Completed { usage, sources });
                break;
            }
            StreamEvent::Error(e) => {
                let _ = ui_tx.send(UiEvent::Error(e));
                break;
            }
        }
    }
}


