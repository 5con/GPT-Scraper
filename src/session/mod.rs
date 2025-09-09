use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::config::config_dir;
use crate::io::SourceRef;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SessionData {
    pub messages: Vec<(String, String)>,
    pub sources: Vec<SourceRef>,
}

pub fn last_session_path() -> Result<std::path::PathBuf> {
    Ok(config_dir()?.join("last_session.json"))
}

pub fn save_last_session(data: &SessionData) -> Result<()> {
    let path = last_session_path()?;
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).ok(); }
    let s = serde_json::to_string_pretty(data)?;
    std::fs::write(&path, s).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn load_last_session() -> Result<SessionData> {
    let path = last_session_path()?;
    let s = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let data: SessionData = serde_json::from_str(&s)?;
    Ok(data)
}


