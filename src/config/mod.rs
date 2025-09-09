use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProvidersConfig {
    #[serde(default)]
    pub openai: OpenAIProvider,
    #[serde(default)]
    pub tavily: TavilyProvider,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAIProvider {
    #[serde(default = "default_openai_base")] 
    pub api_base: String,
    #[serde(default = "default_timeout_secs")] 
    pub timeout_secs: u64,
}

impl Default for OpenAIProvider {
    fn default() -> Self {
        Self { api_base: default_openai_base(), timeout_secs: default_timeout_secs() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TavilyProvider {
    #[serde(default = "default_tavily_endpoint")] 
    pub endpoint: String,
}

fn default_openai_base() -> String { "https://api.openai.com/v1".to_string() }
fn default_tavily_endpoint() -> String { "https://api.tavily.com/search".to_string() }
fn default_timeout_secs() -> u64 { 60 }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProfilesConfig {
    #[serde(default)]
    pub default: Profile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default = "default_model")] 
    pub model: String,
    #[serde(default = "default_research")] 
    pub research: bool,
    #[serde(default = "default_search_provider")] 
    pub search_provider: String,
    #[serde(default = "default_max_pages")] 
    pub max_pages: u8,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            model: default_model(),
            research: default_research(),
            search_provider: default_search_provider(),
            max_pages: default_max_pages(),
        }
    }
}

fn default_model() -> String { "gpt-5".to_string() }
fn default_research() -> bool { true }
fn default_search_provider() -> String { "tavily".to_string() }
fn default_max_pages() -> u8 { 10 }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub profiles: ProfilesConfig,
    #[serde(default)]
    pub providers: ProvidersConfig,

    #[serde(skip)]
    pub active_profile: String,
}

impl AppConfig {
    pub fn active_profile_name(&self) -> &str { &self.active_profile }
    pub fn active_model(&self) -> &str { &self.profiles.default.model }
}

pub fn config_dir() -> Result<PathBuf> {
    let dirs = ProjectDirs::from("", "", "gpt-scraper").context("no project dirs on this OS")?;
    Ok(dirs.config_dir().to_path_buf())
}

pub fn load_or_default() -> Result<AppConfig> {
    let dir = config_dir()?;
    let path = dir.join("config.toml");

    if path.exists() {
        let content = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let mut cfg: AppConfig = toml::from_str(&content).context("parsing config.toml")?;
        if cfg.active_profile.is_empty() {
            cfg.active_profile = "default".to_string();
        }
        Ok(cfg)
    } else {
        // ensure dir exists
        fs::create_dir_all(&dir).ok();
        let mut cfg = AppConfig::default();
        cfg.active_profile = "default".to_string();
        // write a starter config
        let starter = toml::to_string_pretty(&cfg).unwrap_or_default();
        let _ = fs::write(&path, starter);
        Ok(cfg)
    }
}

