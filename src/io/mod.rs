use anyhow::{Context, Result};
use csv::{ReaderBuilder, WriterBuilder, StringRecord};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonDoc {
    pub meta: JsonMeta,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonMeta {
    pub task: String,
    pub version: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SourceRef {
    pub title: String,
    pub url: String,
    pub quote: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Item {
    pub id: String,
    pub question: String,
    pub answer: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub sources: Vec<SourceRef>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

pub fn read_json(path: &Path) -> Result<JsonDoc> {
    let s = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let doc: JsonDoc = serde_json::from_str(&s).context("parsing JSON QA file")?;
    if doc.meta.task != "qa" {
        anyhow::bail!("meta.task must be 'qa'");
    }
    Ok(doc)
}

pub fn write_json(path: &Path, doc: &JsonDoc) -> Result<()> {
    let s = serde_json::to_string_pretty(doc)?;
    fs::write(path, s).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn read_csv(path: &Path) -> Result<Vec<Item>> {
    let doc = read_csv_doc(path)?;
    Ok(doc.items)
}

#[derive(Debug, Clone)]
pub struct CsvDoc {
    pub headers: Vec<String>,
    pub items: Vec<Item>,
}

pub fn read_csv_doc(path: &Path) -> Result<CsvDoc> {
    let mut rdr = ReaderBuilder::new().from_path(path)?;
    let headers = rdr.headers()?.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if !headers.iter().any(|h| h == "id") || !headers.iter().any(|h| h == "question") {
        anyhow::bail!("CSV must include headers 'id' and 'question'");
    }
    let mut items = Vec::new();
    for result in rdr.records() {
        let rec = result?;
        items.push(record_to_item(&headers, &rec)?);
    }
    Ok(CsvDoc { headers, items })
}

fn record_to_item(headers: &[String], rec: &StringRecord) -> Result<Item> {
    let mut id = String::new();
    let mut question = String::new();
    let mut answer: Option<String> = None;
    let mut notes = String::new();
    let mut sources: Vec<SourceRef> = Vec::new();
    let mut extra: serde_json::Map<String, serde_json::Value> = serde_json::Map::new();
    for (i, h) in headers.iter().enumerate() {
        let val = rec.get(i).unwrap_or("");
        match h.as_str() {
            "id" => id = val.to_string(),
            "question" => question = val.to_string(),
            "answer" => answer = if val.is_empty() { None } else { Some(val.to_string()) },
            "notes" => notes = val.to_string(),
            "sources" => {
                if !val.is_empty() {
                    if let Ok(v) = serde_json::from_str::<Vec<SourceRef>>(val) { sources = v; }
                }
            }
            _ => { extra.insert(h.clone(), serde_json::Value::String(val.to_string())); }
        }
    }
    Ok(Item { id, question, answer, notes, sources, extra })
}

pub fn write_csv(path: &Path, items: &[Item]) -> Result<()> {
    // Compute headers preserving at least id,question,answer,notes,sources and any known extras from first row
    let mut headers: Vec<String> = vec!["id".into(), "question".into(), "answer".into(), "notes".into(), "sources".into()];
    if let Some(first) = items.first() {
        for k in first.extra.keys() {
            if !headers.contains(k) { headers.push(k.clone()); }
        }
    }
    write_csv_doc(path, &CsvDoc { headers, items: items.to_vec() })
}

pub fn write_csv_doc(path: &Path, doc: &CsvDoc) -> Result<()> {
    let mut wtr = WriterBuilder::new().from_path(path)?;
    wtr.write_record(doc.headers.iter())?;
    for item in &doc.items {
        let mut row: Vec<String> = Vec::with_capacity(doc.headers.len());
        for h in &doc.headers {
            let val = match h.as_str() {
                "id" => item.id.clone(),
                "question" => item.question.clone(),
                "answer" => item.answer.clone().unwrap_or_default(),
                "notes" => item.notes.clone(),
                "sources" => serde_json::to_string(&item.sources).unwrap_or_else(|_| "[]".into()),
                _ => item.extra.get(h).map(|v| v.as_str().unwrap_or(&v.to_string()).to_string()).unwrap_or_default(),
            };
            row.push(val);
        }
        wtr.write_record(&row)?;
    }
    wtr.flush()?;
    Ok(())
}

