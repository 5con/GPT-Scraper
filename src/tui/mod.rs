use std::io;

use anyhow::Result;
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode};
use crossterm::execute;
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Terminal;

use crate::config::AppConfig;
use crate::engine::{start_conversation, ConversationConfig, UiEvent};
use crate::llm::{OpenAiClient};
use crate::prompts::{base_system_prompt, persona_prompt};
use crate::session::{save_last_session, SessionData};

pub async fn run_tui(cfg: AppConfig) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal, cfg);

    disable_raw_mode().ok();
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture).ok();
    terminal.show_cursor().ok();

    res
}

struct AppState {
    input: String,
    messages: Vec<(String, String)>, // (role, text)
    research_on: bool,
    model_name: String,
    cost_line: String,
    sources: Vec<crate::io::SourceRef>,
    ui_rx: Option<tokio::sync::mpsc::UnboundedReceiver<UiEvent>>,
    active_assistant_idx: Option<usize>,
    persona: String,
}

fn header_line(model: &str, research: bool, profile: &str, persona: &str) -> Line<'static> {
    let research_label = if research { "ON" } else { "OFF" };
    Line::from(vec![
        Span::raw(" Model: "),
        Span::styled(model.to_string(), Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("   Research: ["),
        Span::styled(research_label, Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("]   Profile: "),
        Span::styled(profile.to_string(), Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("   Persona: "),
        Span::styled(persona.to_string(), Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" "),
    ])
}

fn draw_ui(term: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &AppState, profile: &str) -> Result<()> {
    term.draw(|f| {
        let size = f.size();

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Min(3),
                Constraint::Length(3),
            ])
            .split(size);

        let header = Paragraph::new(Text::from(header_line(&app.model_name, app.research_on, profile, &app.persona)));
        f.render_widget(header, chunks[0]);

        let top_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(chunks[1]);

        let messages_block = Block::default().borders(Borders::ALL).title("Messages");
        let mut lines: Vec<Line> = Vec::new();
        for (role, text) in &app.messages {
            let prefix = format!("{}: ", role);
            lines.push(Line::from(vec![Span::styled(prefix, Style::default().add_modifier(Modifier::BOLD)), Span::raw(text.clone())]));
        }
        let messages_par = Paragraph::new(Text::from(lines)).block(messages_block).wrap(Wrap { trim: false });
        f.render_widget(messages_par, top_chunks[0]);

        let sources_block = Block::default().borders(Borders::ALL).title("Sources");
        let mut src_lines: Vec<Line> = Vec::new();
        for (i, s) in app.sources.iter().enumerate() {
            let label = format!("[{}] {}", i + 1, s.title);
            src_lines.push(Line::from(Span::raw(label)));
        }
        let sources_par = Paragraph::new(Text::from(src_lines)).block(sources_block).wrap(Wrap { trim: true });
        f.render_widget(sources_par, top_chunks[1]);

        let input_title = if app.cost_line.is_empty() { "Prompt >".to_string() } else { format!("Prompt >   {}", app.cost_line) };
        let input_block = Block::default().borders(Borders::ALL).title(input_title);
        let input_par = Paragraph::new(app.input.as_str()).block(input_block);
        f.render_widget(input_par, chunks[2]);
    })?;
    Ok(())
}

fn run_app(term: &mut Terminal<CrosstermBackend<io::Stdout>>, cfg: AppConfig) -> Result<()> {
    let mut app = AppState {
        input: String::new(),
        messages: Vec::new(),
        research_on: cfg.profiles.default.research,
        model_name: cfg.profiles.default.model.clone(),
        cost_line: String::new(),
        sources: Vec::new(),
        ui_rx: None,
        active_assistant_idx: None,
        persona: "Base".to_string(),
    };

    let profile = cfg.active_profile_name().to_string();
    draw_ui(term, &app, &profile)?;

    loop {
        // Drain any streaming events to update UI
        if let Some(rx) = &mut app.ui_rx {
            while let Ok(evt) = rx.try_recv() {
                match evt {
                    UiEvent::TextDelta(d) => {
                        if let Some(idx) = app.active_assistant_idx { app.messages[idx].1.push_str(&d); }
                    }
                    UiEvent::Completed { usage, sources } => {
                        app.cost_line = format!("prompt {} tok, output {} tok, est ${:.4}", usage.input_tokens, usage.output_tokens, usage.cost_usd_estimate);
                        app.sources = sources;
                        let sess = SessionData { messages: app.messages.clone(), sources: app.sources.clone() };
                        let _ = save_last_session(&sess);
                        app.ui_rx = None;
                        app.active_assistant_idx = None;
                    }
                    UiEvent::Error(e) => {
                        if let Some(idx) = app.active_assistant_idx { app.messages[idx].1.push_str(&format!("\n[error] {}", e)); }
                        app.ui_rx = None;
                        app.active_assistant_idx = None;
                    }
                }
            }
        }

        if event::poll(std::time::Duration::from_millis(100))? {
            match event::read()? {
                Event::Key(key) => match key.code {
                    KeyCode::Char('c') if key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL) => {
                        break;
                    }
                    KeyCode::Esc => break,
                    KeyCode::Enter => {
                        if !app.input.trim().is_empty() {
                            app.messages.push(("You".to_string(), app.input.clone()));
                            // Start streaming conversation
                            let mut system = base_system_prompt();
                            if let Some(p) = persona_prompt(&app.persona) {
                                system.push_str("\n");
                                system.push_str(&p);
                            }
                            let user = app.input.clone();
                            let model = app.model_name.clone();
                            let research = app.research_on;
                            app.messages.push(("Assistant".to_string(), String::new()));
                            let last_idx = app.messages.len() - 1;
                            app.active_assistant_idx = Some(last_idx);
                            // spawn stream and store receiver
                            let client = std::sync::Arc::new(OpenAiClient::new());
                            let (ui_tx, ui_rx) = tokio::sync::mpsc::unbounded_channel::<UiEvent>();
                            let sys = system.clone();
                            let usr = user.clone();
                            let mdl = model.clone();
                            let rsch = research;
                            tokio::spawn(async move {
                                if let Ok(mut rx) = crate::engine::start_conversation(client, sys, usr, ConversationConfig { model: mdl, research: rsch }).await {
                                    while let Some(evt) = rx.recv().await { let _ = ui_tx.send(evt); }
                                }
                            });
                            app.ui_rx = Some(ui_rx);
                            app.input.clear();
                        }
                    }
                    KeyCode::Backspace => {
                        app.input.pop();
                    }
                    KeyCode::F(3) => {
                        // Toggle research
                        app.research_on = !app.research_on;
                    }
                    KeyCode::F(5) => {
                        // Export current session to Markdown
                        let sess = SessionData { messages: app.messages.clone(), sources: app.sources.clone() };
                        if let Err(e) = save_last_session(&sess) { tracing::warn!(%e, "failed to save session"); }
                        let path = match crate::config::config_dir() { Ok(d) => d.join("last-session.md"), Err(_) => std::path::PathBuf::from("last-session.md") };
                        if let Err(e) = crate::export::save_session_markdown(&path, &sess.messages, &sess.sources) { tracing::warn!(%e, "export failed"); }
                        app.cost_line = format!("exported to {}", path.display());
                    }
                    KeyCode::F(2) => {
                        // Cycle model among discovered list (placeholder picker)
                        let models = vec!["gpt-5".to_string(), "gpt-4o".to_string(), "o3".to_string()];
                        if let Some(pos) = models.iter().position(|m| m == &app.model_name) {
                            let next = (pos + 1) % models.len();
                            app.model_name = models[next].clone();
                        } else {
                            app.model_name = models[0].clone();
                        }
                    }
                    KeyCode::F(4) => {
                        // Cycle persona
                        let personas = vec!["Base", "Tutor", "Code assistant", "Analyst", "Plain & terse"];
                        if let Some(pos) = personas.iter().position(|p| p == &app.persona) {
                            let next = (pos + 1) % personas.len();
                            app.persona = personas[next].to_string();
                        } else {
                            app.persona = "Base".to_string();
                        }
                    }
                    KeyCode::Char(ch) => {
                        app.input.push(ch);
                    }
                    _ => {}
                },
                Event::Resize(_, _) => {
                    // handled in draw
                }
                _ => {}
            }
            draw_ui(term, &app, &profile)?;
        }
    }
    Ok(())
}


