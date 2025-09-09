use std::env;

use tracing_subscriber::{fmt, prelude::*, EnvFilter};

pub fn init_tracing() {
    let default_level = "info";
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));

    let fmt_layer = fmt::layer()
        .with_target(false)
        .with_level(true)
        .with_ansi(cfg!(windows));

    tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer)
        .init();

    // Best-effort: redact secrets present in env from being printed by accident (not full-proof)
    for key in ["OPENAI_API_KEY", "TAVILY_API_KEY", "SERPAPI_API_KEY"] {
        if let Ok(val) = env::var(key) {
            if !val.is_empty() {
                tracing::debug!(secret = key, len = val.len(), "secret present (redacted)");
            }
        }
    }
}

