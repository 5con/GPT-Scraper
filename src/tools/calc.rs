use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalcArgs {
    pub expression: String,
}

pub fn evaluate(expression: &str) -> Result<f64> {
    let value = meval::eval_str(expression)?;
    Ok(value)
}

