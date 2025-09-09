use anyhow::Result;
use serde::{Deserialize, Serialize};

pub mod calc;
pub mod search;
pub mod fetch;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub name: String,
    pub result: serde_json::Value,
}

pub async fn execute_tool(name: &str, args: serde_json::Value) -> Result<ToolResult> {
    match name {
        "calculator" => {
            let input: calc::CalcArgs = serde_json::from_value(args)?;
            let value = calc::evaluate(&input.expression)?;
            Ok(ToolResult { name: name.into(), result: serde_json::json!({"value": value}) })
        }
        "web_search" => {
            let input: search::SearchArgs = serde_json::from_value(args)?;
            let provider = search::providers::TavilyProvider::from_env();
            let hits = provider.search(&input.query, input.max_results.unwrap_or(5)).await?;
            Ok(ToolResult { name: name.into(), result: serde_json::json!({"results": hits}) })
        }
        "web_fetch" => {
            let input: fetch::FetchArgs = serde_json::from_value(args)?;
            let page = fetch::fetch_readable(&input.url).await?;
            Ok(ToolResult { name: name.into(), result: serde_json::to_value(page)? })
        }
        _ => anyhow::bail!("unknown tool: {name}"),
    }
}

