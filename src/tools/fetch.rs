use anyhow::{Context, Result};
use readability::extractor;
use robotstxt::DefaultMatcher;
use serde::{Deserialize, Serialize};
use std::time::Duration;
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FetchArgs {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub title: String,
    pub text: String,
    pub url: String,
}

pub async fn fetch_readable(url: &str) -> Result<Page> {
    let url_parsed = Url::parse(url).context("invalid url")?;
    let offline = std::env::var("GPT_SCRAPER_OFFLINE").ok().map(|v| v == "1" || v.to_lowercase() == "true").unwrap_or(false);
    if offline {
        // Return a minimal mock page
        return Ok(Page { title: "offline".into(), text: "offline mode: content unavailable".into(), url: url_parsed.to_string() });
    }
    // Basic robots.txt respect
    if let Some(robots_url) = url_parsed.join("/robots.txt").ok() {
        if let Ok(text) = reqwest::get(robots_url).await.and_then(|r| r.text().await) {
            let robots = robotstxt::RobotFileParser::parse_with_matcher(&text, DefaultMatcher);
            if !robots.is_allowed("gpt-scraper-bot", url) {
                anyhow::bail!("robots disallow: {url}");
            }
        }
    }

    let client = reqwest::Client::builder()
        .user_agent("gpt-scraper/0.1 (+https://example.com)")
        .timeout(Duration::from_secs(20))
        .build()?;
    let resp = client.get(url).send().await?;
    let base_url = resp.url().to_string();
    let html = resp.text().await?;
    let article = extractor::extract(&html);
    let title = article.title.unwrap_or_else(|| "".into());
    let text = article.content.unwrap_or_else(|| "".into());
    Ok(Page { title, text, url: base_url })
}

