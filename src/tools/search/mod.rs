use anyhow::Result;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchArgs {
    pub query: String,
    pub max_results: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub title: String,
    pub url: Url,
    pub snippet: String,
}

#[async_trait]
pub trait SearchProvider: Send + Sync {
    async fn search(&self, query: &str, max_results: u8) -> Result<Vec<SearchHit>>;
}

pub mod providers {
    use super::*;
    use std::env;

    pub struct TavilyProvider {
        pub endpoint: String,
        pub api_key: Option<String>,
        pub client: reqwest::Client,
        pub offline: bool,
    }

    impl TavilyProvider {
        pub fn from_env() -> Self {
            let endpoint = env::var("TAVILY_ENDPOINT").unwrap_or_else(|_| "https://api.tavily.com/search".into());
            let api_key = env::var("TAVILY_API_KEY").ok();
            let client = reqwest::Client::builder().build().expect("client");
            let offline = env::var("GPT_SCRAPER_OFFLINE").ok().map(|v| v == "1" || v.to_lowercase() == "true").unwrap_or(false) || api_key.is_none();
            Self { endpoint, api_key, client, offline }
        }
    }

    #[async_trait]
    impl super::SearchProvider for TavilyProvider {
        async fn search(&self, query: &str, max_results: u8) -> Result<Vec<SearchHit>> {
            // Minimal call; in offline/no-key mode, return empty
            if self.offline { return Ok(vec![]); }
            let req = self.client
                .post(&self.endpoint)
                .header("Content-Type", "application/json")
                .bearer_auth(self.api_key.clone().unwrap())
                .json(&serde_json::json!({
                    "query": query,
                    "max_results": max_results.min(10) as u32,
                }));
            let resp = req.send().await?;
            if !resp.status().is_success() {
                return Ok(vec![]);
            }
            let v: serde_json::Value = resp.json().await?;
            let mut hits = Vec::new();
            if let Some(arr) = v.get("results").and_then(|r| r.as_array()) {
                for item in arr {
                    let title = item.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let url = item.get("url").and_then(|x| x.as_str()).unwrap_or("");
                    if let Ok(url) = Url::parse(url) {
                        let snippet = item.get("snippet").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        hits.push(SearchHit { title, url, snippet });
                    }
                }
            }
            Ok(hits)
        }
    }
}


