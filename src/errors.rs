use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("network error: {0}")]
    Network(String),
    #[error("http {code}: {message}")]
    Http { code: u16, message: String },
    #[error("invalid input: {0}")]
    Invalid(String),
    #[error("robots disallow: {0}")]
    Robots(String),
    #[error("tool error: {0}")]
    Tool(String),
}

