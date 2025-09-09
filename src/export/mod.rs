use crate::io::Item;

pub fn render_markdown(messages: &[(String, String)], sources: &[crate::io::SourceRef]) -> String {
    let mut out = String::new();
    out.push_str("# GPT-Scraper Session\n\n");
    for (role, text) in messages {
        out.push_str(&format!("**{}**:\n\n{}\n\n", role, text));
    }
    if !sources.is_empty() {
        out.push_str("## Sources\n\n");
        for (i, s) in sources.iter().enumerate() {
            out.push_str(&format!("[{}] {} — {}\n", i + 1, s.title, s.url));
        }
    }
    out
}

pub fn write_markdown(path: &std::path::Path, content: &str) -> std::io::Result<()> {
    std::fs::write(path, content)
}

pub fn save_session_markdown(path: &std::path::Path, messages: &[(String, String)], sources: &[crate::io::SourceRef]) -> std::io::Result<()> {
    let md = render_markdown(messages, sources);
    write_markdown(path, &md)
}

