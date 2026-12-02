use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum JbHttpError {
    #[error("Parse error at line {line}: {message}")]
    Parse { line: usize, message: String },

    #[error("I/O error for '{path}': {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Environment error: {0}")]
    Env(String),

    #[error("Variable resolution error: {0}")]
    Variable(String),

    #[error("HTTP execution error: {0}")]
    Http(String),

    #[error("WebSocket error: {0}")]
    WebSocket(String),

    #[error("Script error ({phase}): {message}")]
    Script { phase: String, message: String },

    #[error("cURL conversion error: {0}")]
    Curl(String),

    #[error("Request not found: {0}")]
    RequestNotFound(String),

    #[error("Execution aborted by script (client.exit())")]
    Aborted,

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, JbHttpError>;
