use thiserror::Error;

/// Platform abstraction errors.
#[derive(Debug, Error)]
pub enum PlatformError {
    /// Underlying OS I/O error.
    #[error("platform I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// Operation requires elevation that was cancelled or unavailable.
    #[error("elevation required or denied: {0}")]
    ElevationDenied(String),

    /// Requested operation is not supported on the current OS.
    #[error("unsupported on this platform: {0}")]
    Unsupported(String),

    /// External OS command returned a non-zero status.
    #[error("system command failed: {0}")]
    CommandFailed(String),

    /// Operating-system socket enumeration failed.
    #[error("socket enumeration failed: {0}")]
    SocketEnumeration(String),
}
