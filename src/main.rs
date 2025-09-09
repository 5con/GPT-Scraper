mod config;
mod log;
mod tui;
mod llm;
mod tools;
mod io;
mod prompts;
mod export;
mod engine;
mod errors;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[tokio::main]
async fn main() -> Result<()> {
    log::init_tracing();

    let cfg = config::load_or_default()?;
    tracing::info!(profile = %cfg.active_profile_name(), model = %cfg.active_model(), "starting gpt-scraper");

    let args = Cli::parse();
    match args.command.unwrap_or(Command::Tui) {
        Command::Tui => tui::run_tui(cfg).await,
        Command::Answer { input, out, research } => {
            use std::path::PathBuf;
            use engine::{run_to_completion, ConversationConfig};
            use prompts::base_system_prompt;

            let path = PathBuf::from(&input);
            let system = base_system_prompt();
            let client = std::sync::Arc::new(llm::OpenAiClient::new());

            if input.ends_with(".json") {
                let mut doc = io::read_json(&path)?;
                for item in doc.items.iter_mut() {
                    if item.question.trim().is_empty() { continue; }
                    let (text, sources, _usage) = run_to_completion(client.clone(), system.clone(), item.question.clone(), ConversationConfig { model: cfg.profiles.default.model.clone(), research }).await?;
                    item.answer = Some(text);
                    item.sources = sources;
                }
                let outp = out.map(PathBuf::from).unwrap_or(path.clone());
                io::write_json(&outp, &doc)?;
            } else if input.ends_with(".csv") {
                let mut items = io::read_csv(&path)?;
                for item in items.iter_mut() {
                    if item.question.trim().is_empty() { continue; }
                    let (text, sources, _usage) = run_to_completion(client.clone(), system.clone(), item.question.clone(), ConversationConfig { model: cfg.profiles.default.model.clone(), research }).await?;
                    item.answer = Some(text);
                    item.sources = sources;
                }
                let outp = out.map(PathBuf::from).unwrap_or(path.clone());
                io::write_csv(&outp, &items)?;
            } else {
                anyhow::bail!("unsupported file type: expected .json or .csv");
            }
            Ok(())
        }
        Command::Export { out } => {
            use session::load_last_session;
            let sess = load_last_session()?;
            let outp = std::path::PathBuf::from(out);
            export::save_session_markdown(&outp, &sess.messages, &sess.sources)?;
            Ok(())
        }
    }
}

#[derive(Debug, Parser)]
#[command(name = "gpt-scraper", version, about = "TUI research assistant")] 
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Run the interactive TUI
    Tui,
    /// Answer a JSON/CSV file
    Answer { #[arg(long = "in")] input: String, #[arg(long = "out")] out: Option<String>, #[arg(long)] research: bool },
    /// Export the last session to Markdown
    Export { #[arg(long = "out")] out: String },
}

