use serde::{Deserialize, Serialize};
use specta::Type;
use thiserror::Error;

/// Domain errors for OpenDEV core operations.
#[derive(Debug, Error)]
pub enum CoreError {
    /// Failed to resolve platform application directories.
    #[error("unable to determine application directories")]
    DirectoriesUnavailable,

    /// Filesystem I/O error.
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),

    /// SQLite database error.
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    /// JSON serialization or deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Validation error on user-supplied or configuration input.
    #[error("validation error: {0}")]
    Validation(String),

    /// Requested entity was not found.
    #[error("{entity} not found: {id}")]
    NotFound {
        /// Entity category (e.g. `service`, `site`).
        entity: &'static str,
        /// Entity identifier.
        id: String,
    },
}

/// Serializable error returned across the Tauri IPC boundary.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct IpcError {
    /// Stable machine-readable error code.
    pub code: String,
    /// Human-readable description suitable for UI display.
    pub message: String,
}

impl IpcError {
    /// Construct a new [`IpcError`].
    #[must_use]
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for IpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for IpcError {}

impl From<CoreError> for IpcError {
    fn from(err: CoreError) -> Self {
        let code = match &err {
            CoreError::DirectoriesUnavailable => "DIRECTORIES_UNAVAILABLE",
            CoreError::Io(_) => "IO_ERROR",
            CoreError::Database(_) => "DATABASE_ERROR",
            CoreError::Serialization(_) => "SERIALIZATION_ERROR",
            CoreError::Validation(_) => "VALIDATION_ERROR",
            CoreError::NotFound { .. } => "NOT_FOUND",
        };
        Self::new(code, err.to_string())
    }
}
