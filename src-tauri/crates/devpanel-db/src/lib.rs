//! Database service helpers, connection builders, and backup/restore metadata.

use serde::{Deserialize, Serialize};
use specta::Type;
use thiserror::Error;

/// Database helper errors.
#[derive(Debug, Error)]
pub enum DbHelperError {
    /// Invalid connection parameter.
    #[error("invalid database configuration: {0}")]
    InvalidConfig(String),
}

/// Supported local database engines.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DbEngine {
    /// MariaDB / MySQL.
    MariaDb,
    /// PostgreSQL.
    Postgres,
    /// Redis / Valkey.
    Redis,
}

/// Quick-connect details shown in the Databases UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct DbConnectionInfo {
    /// Engine type.
    pub engine: DbEngine,
    /// Hostname (always `127.0.0.1`).
    pub host: String,
    /// TCP port.
    pub port: u16,
    /// Default username.
    pub username: String,
    /// Formatted connection URI.
    pub uri: String,
}

/// Build standard localhost connection info for a database engine.
#[must_use]
pub fn default_connection_info(engine: DbEngine, port: u16) -> DbConnectionInfo {
    match engine {
        DbEngine::MariaDb => DbConnectionInfo {
            engine,
            host: "127.0.0.1".to_string(),
            port,
            username: "root".to_string(),
            uri: format!("mysql://root@127.0.0.1:{port}"),
        },
        DbEngine::Postgres => DbConnectionInfo {
            engine,
            host: "127.0.0.1".to_string(),
            port,
            username: "postgres".to_string(),
            uri: format!("postgresql://postgres@127.0.0.1:{port}/postgres"),
        },
        DbEngine::Redis => DbConnectionInfo {
            engine,
            host: "127.0.0.1".to_string(),
            port,
            username: String::new(),
            uri: format!("redis://127.0.0.1:{port}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_localhost_uris() {
        let pg = default_connection_info(DbEngine::Postgres, 5432);
        assert_eq!(pg.host, "127.0.0.1");
        assert_eq!(pg.uri, "postgresql://postgres@127.0.0.1:5432/postgres");
    }
}
