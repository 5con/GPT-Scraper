GPT-Scraper — TUI research assistant with OpenAI Responses API, web search/fetch, and file Q&A.

Quick start

1) Install Rust (stable) and set env vars:

```
OPENAI_API_KEY=sk-...
TAVILY_API_KEY=tvly_...
```

2) Build:

```
cargo build --release
```

3) Run:

```
target/release/gpt-scraper
```

JSON/CSV formats

- JSON requires:

```
{
  "meta": { "task": "qa", "version": 1 },
  "items": [ { "id": "Q1", "question": "..." } ]
}
```

- CSV requires headers `id,question`. Optional: `answer,notes`. Tool adds `sources`.

Safety defaults

- Robots respected, 10-page cap, no telemetry. Keys redacted in logs.

Offline/dev mode

- Set `GPT_SCRAPER_OFFLINE=1` to use a mock LLM stream and disable network calls for search/fetch. Useful for tests and development without keys.

CLI

```
# TUI
gpt-scraper

# Answer a file (writes in-place or to --out)
gpt-scraper answer --in questions.json --research

# Export last session to Markdown
gpt-scraper export --out last-session.md
```
