pub fn base_system_prompt() -> String {
    "You are GPT-Scraper. Prefer concise, accurate answers. If tool calls were used, include citations with numeric references and a Sources list (title — URL). Quote short phrases for key facts. Render markdown.".to_string()
}

pub fn personas() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Base", "Concise, grounded answers with citations when tools used."),
        ("Tutor", "Explain step-by-step, with simple analogies and checks."),
        ("Code assistant", "Show minimal, correct code with brief notes."),
        ("Analyst", "Structured bullets, assumptions, and clear takeaways."),
        ("Plain & terse", "Answer in as few words as possible, no fluff."),
    ]
}

pub fn persona_prompt(name: &str) -> Option<String> {
    for (n, desc) in personas() {
        if n.eq_ignore_ascii_case(name) { return Some(format!("Persona: {} — {}", n, desc)); }
    }
    None
}

