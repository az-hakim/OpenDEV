//! Core domain types, SQLite persistence, application paths, and error definitions.

pub mod db;
pub mod env;
pub mod error;
pub mod models;
pub mod paths;

pub use db::AppDatabase;
pub use env::{EnvFile, EnvLine};
pub use error::{CoreError, IpcError};
pub use models::*;
pub use paths::AppPaths;
