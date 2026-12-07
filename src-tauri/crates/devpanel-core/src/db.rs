use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::CoreError;
use crate::models::{
    AppSettings, CreateSiteInput, InstalledRuntime, RestartPolicy, RollbackEntry, RuntimeKind,
    ServiceKind, ServiceRecord, ServiceStatus, SiteRecord, ThemePreference,
};

/// Thread-safe SQLite store for OpenDEV state, services, sites, settings, and rollbacks.
#[derive(Clone)]
pub struct AppDatabase {
    conn: Arc<Mutex<Connection>>,
}

impl AppDatabase {
    /// Open (or create) the SQLite database at `path` and run schema migrations.
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        db.seed_default_services()?;
        Ok(db)
    }

    /// Open an in-memory SQLite database (useful for tests).
    pub fn open_in_memory() -> Result<Self, CoreError> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.migrate()?;
        db.seed_default_services()?;
        Ok(db)
    }

    fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, CoreError>,
    ) -> Result<T, CoreError> {
        let guard = self
            .conn
            .lock()
            .map_err(|_| CoreError::Validation("database mutex poisoned".to_string()))?;
        f(&guard)
    }

    fn migrate(&self) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            conn.execute_batch(
                r#"
                CREATE TABLE IF NOT EXISTS services (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    kind TEXT NOT NULL,
                    status TEXT NOT NULL,
                    port INTEGER NOT NULL,
                    version TEXT,
                    auto_start INTEGER NOT NULL DEFAULT 0,
                    restart_policy TEXT NOT NULL DEFAULT 'on_failure',
                    pid INTEGER,
                    log_path TEXT
                );

                CREATE TABLE IF NOT EXISTS sites (
                    id TEXT PRIMARY KEY,
                    name TEXT NOT NULL,
                    domain TEXT NOT NULL UNIQUE,
                    path TEXT NOT NULL,
                    document_root TEXT NOT NULL,
                    php_version TEXT,
                    node_version TEXT,
                    https_enabled INTEGER NOT NULL DEFAULT 1,
                    xdebug_enabled INTEGER NOT NULL DEFAULT 0,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS runtimes (
                    id TEXT PRIMARY KEY,
                    kind TEXT NOT NULL,
                    version TEXT NOT NULL,
                    install_path TEXT NOT NULL,
                    sha256 TEXT NOT NULL,
                    is_default INTEGER NOT NULL DEFAULT 0,
                    installed_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS rollback_state (
                    id TEXT PRIMARY KEY,
                    action_kind TEXT NOT NULL,
                    target TEXT NOT NULL,
                    before_state_json TEXT NOT NULL,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value_json TEXT NOT NULL
                );
                "#,
            )?;
            Ok(())
        })
    }

    fn seed_default_services(&self) -> Result<(), CoreError> {
        let defaults = [
            (
                "caddy",
                "Caddy Web Server",
                ServiceKind::Caddy,
                8080_u16,
                true,
            ),
            ("dns", "Local .test DNS", ServiceKind::Dns, 5353_u16, true),
            ("mariadb", "MariaDB", ServiceKind::MariaDb, 3306_u16, false),
            (
                "postgres",
                "PostgreSQL",
                ServiceKind::Postgres,
                5432_u16,
                false,
            ),
            ("redis", "Redis", ServiceKind::Redis, 6379_u16, false),
            (
                "mailpit",
                "Mailpit SMTP",
                ServiceKind::Mailpit,
                8025_u16,
                false,
            ),
        ];

        self.with_conn(|conn| {
            for (id, name, kind, port, auto_start) in defaults {
                let kind_str = serde_json::to_string(&kind)?;
                let status_str = serde_json::to_string(&ServiceStatus::NotInstalled)?;
                let policy_str = serde_json::to_string(&RestartPolicy::OnFailure)?;
                conn.execute(
                    r#"
                    INSERT OR IGNORE INTO services (id, name, kind, status, port, version, auto_start, restart_policy, pid, log_path)
                    VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6, ?7, NULL, NULL)
                    "#,
                    params![
                        id,
                        name,
                        kind_str.trim_matches('"'),
                        status_str.trim_matches('"'),
                        i64::from(port),
                        i64::from(auto_start),
                        policy_str.trim_matches('"'),
                    ],
                )?;
            }
            Ok(())
        })
    }

    /// List all registered services ordered consistently.
    pub fn list_services(&self) -> Result<Vec<ServiceRecord>, CoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, kind, status, port, version, auto_start, restart_policy, pid, log_path FROM services ORDER BY rowid ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                let kind_raw: String = row.get(2)?;
                let status_raw: String = row.get(3)?;
                let policy_raw: String = row.get(7)?;
                let port_i64: i64 = row.get(4)?;
                let auto_start_i64: i64 = row.get(6)?;
                let pid_opt: Option<i64> = row.get(8)?;

                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    kind_raw,
                    status_raw,
                    port_i64,
                    row.get::<_, Option<String>>(5)?,
                    auto_start_i64,
                    policy_raw,
                    pid_opt,
                    row.get::<_, Option<String>>(9)?,
                ))
            })?;

            let mut out = Vec::new();
            for row in rows {
                let (id, name, kind_raw, status_raw, port_i64, version, auto_i64, policy_raw, pid_opt, log_path) = row?;
                let kind: ServiceKind = serde_json::from_str(&format!("\"{kind_raw}\""))?;
                let status: ServiceStatus = serde_json::from_str(&format!("\"{status_raw}\""))?;
                let restart_policy: RestartPolicy = serde_json::from_str(&format!("\"{policy_raw}\""))?;

                out.push(ServiceRecord {
                    id,
                    name,
                    kind,
                    status,
                    port: u16::try_from(port_i64).unwrap_or(0),
                    version,
                    auto_start: auto_i64 != 0,
                    restart_policy,
                    pid: pid_opt.and_then(|v| u32::try_from(v).ok()),
                    log_path,
                });
            }
            Ok(out)
        })
    }

    /// Update live status, PID, and log path for a service.
    pub fn update_service_runtime(
        &self,
        id: &str,
        status: ServiceStatus,
        pid: Option<u32>,
        log_path: Option<&str>,
    ) -> Result<(), CoreError> {
        let status_raw = serde_json::to_string(&status)?;
        let status_clean = status_raw.trim_matches('"');
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE services SET status = ?1, pid = ?2, log_path = COALESCE(?3, log_path) WHERE id = ?4",
                params![status_clean, pid.map(i64::from), log_path, id],
            )?;
            if changed == 0 {
                return Err(CoreError::NotFound {
                    entity: "service",
                    id: id.to_string(),
                });
            }
            Ok(())
        })
    }

    /// Toggle `auto_start` for a service.
    pub fn set_service_auto_start(&self, id: &str, auto_start: bool) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute(
                "UPDATE services SET auto_start = ?1 WHERE id = ?2",
                params![i64::from(auto_start), id],
            )?;
            if changed == 0 {
                return Err(CoreError::NotFound {
                    entity: "service",
                    id: id.to_string(),
                });
            }
            Ok(())
        })
    }

    /// List all local sites ordered newest first.
    pub fn list_sites(&self) -> Result<Vec<SiteRecord>, CoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, name, domain, path, document_root, php_version, node_version, https_enabled, xdebug_enabled, created_at FROM sites ORDER BY created_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(SiteRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    domain: row.get(2)?,
                    path: row.get(3)?,
                    document_root: row.get(4)?,
                    php_version: row.get(5)?,
                    node_version: row.get(6)?,
                    https_enabled: row.get::<_, i64>(7)? != 0,
                    xdebug_enabled: row.get::<_, i64>(8)? != 0,
                    created_at: row.get(9)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(CoreError::from)
        })
    }

    /// Register a new local site.
    pub fn create_site(&self, input: CreateSiteInput) -> Result<SiteRecord, CoreError> {
        let name = input.name.trim().to_string();
        if name.is_empty() {
            return Err(CoreError::Validation(
                "site name cannot be empty".to_string(),
            ));
        }
        let path = input.path.trim().to_string();
        if path.is_empty() {
            return Err(CoreError::Validation(
                "site path cannot be empty".to_string(),
            ));
        }
        let domain = if input.domain.trim().is_empty() {
            format!(
                "{}.test",
                name.to_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect::<String>()
            )
        } else {
            input.domain.trim().to_lowercase()
        };

        let record = SiteRecord {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            domain,
            path,
            document_root: if input.document_root.trim().is_empty() {
                ".".to_string()
            } else {
                input.document_root.trim().to_string()
            },
            php_version: input.php_version,
            node_version: input.node_version,
            https_enabled: input.https_enabled,
            xdebug_enabled: false,
            created_at: Utc::now().to_rfc3339(),
        };

        self.with_conn(|conn| {
            conn.execute(
                r#"
                INSERT INTO sites (id, name, domain, path, document_root, php_version, node_version, https_enabled, xdebug_enabled, created_at)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                "#,
                params![
                    record.id,
                    record.name,
                    record.domain,
                    record.path,
                    record.document_root,
                    record.php_version,
                    record.node_version,
                    i64::from(record.https_enabled),
                    i64::from(record.xdebug_enabled),
                    record.created_at,
                ],
            )?;
            Ok(())
        })?;

        Ok(record)
    }

    /// Delete a registered site by ID.
    pub fn delete_site(&self, id: &str) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute("DELETE FROM sites WHERE id = ?1", params![id])?;
            if changed == 0 {
                return Err(CoreError::NotFound {
                    entity: "site",
                    id: id.to_string(),
                });
            }
            Ok(())
        })
    }

    /// List installed runtimes.
    pub fn list_runtimes(&self) -> Result<Vec<InstalledRuntime>, CoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, kind, version, install_path, sha256, is_default, installed_at FROM runtimes ORDER BY kind ASC, version DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                let kind_raw: String = row.get(1)?;
                Ok((
                    row.get::<_, String>(0)?,
                    kind_raw,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)? != 0,
                    row.get::<_, String>(6)?,
                ))
            })?;

            let mut out = Vec::new();
            for row in rows {
                let (id, kind_raw, version, install_path, sha256, is_default, installed_at) = row?;
                let kind: RuntimeKind = serde_json::from_str(&format!("\"{kind_raw}\""))?;
                out.push(InstalledRuntime {
                    id,
                    kind,
                    version,
                    install_path,
                    sha256,
                    is_default,
                    installed_at,
                });
            }
            Ok(out)
        })
    }

    /// Load application settings, returning defaults when unset.
    pub fn get_settings(&self) -> Result<AppSettings, CoreError> {
        self.with_conn(|conn| {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT value_json FROM settings WHERE key = 'app_settings'",
                    [],
                    |row| row.get(0),
                )
                .optional()?;
            match raw {
                Some(json) => Ok(serde_json::from_str(&json)?),
                None => Ok(AppSettings::default()),
            }
        })
    }

    /// Save application settings.
    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), CoreError> {
        let json = serde_json::to_string(settings)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO settings (key, value_json) VALUES ('app_settings', ?1) ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
                params![json],
            )?;
            Ok(())
        })
    }

    /// Update just the UI theme preference.
    pub fn set_theme(&self, theme: ThemePreference) -> Result<AppSettings, CoreError> {
        let mut settings = self.get_settings()?;
        settings.theme = theme;
        self.save_settings(&settings)?;
        Ok(settings)
    }

    /// Record a before-state entry for idempotency & rollback (Conflict Guard, hosts, DNS, certs).
    pub fn push_rollback(
        &self,
        action_kind: impl Into<String>,
        target: impl Into<String>,
        before_state_json: impl Into<String>,
    ) -> Result<RollbackEntry, CoreError> {
        let entry = RollbackEntry {
            id: uuid::Uuid::new_v4().to_string(),
            action_kind: action_kind.into(),
            target: target.into(),
            before_state_json: before_state_json.into(),
            created_at: Utc::now().to_rfc3339(),
        };
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO rollback_state (id, action_kind, target, before_state_json, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    entry.id,
                    entry.action_kind,
                    entry.target,
                    entry.before_state_json,
                    entry.created_at,
                ],
            )?;
            Ok(())
        })?;
        Ok(entry)
    }

    /// List active rollback entries newest first.
    pub fn list_rollbacks(&self) -> Result<Vec<RollbackEntry>, CoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, action_kind, target, before_state_json, created_at FROM rollback_state ORDER BY created_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(RollbackEntry {
                    id: row.get(0)?,
                    action_kind: row.get(1)?,
                    target: row.get(2)?,
                    before_state_json: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(CoreError::from)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_services_and_persists_sites_and_settings() {
        let db = AppDatabase::open_in_memory().expect("open memory db");
        let services = db.list_services().expect("list services");
        assert_eq!(services.len(), 6);
        assert_eq!(services[0].id, "caddy");

        let site = db
            .create_site(CreateSiteInput {
                name: "My App".to_string(),
                domain: String::new(),
                path: "/tmp/myapp".to_string(),
                document_root: "public".to_string(),
                php_version: Some("8.3".to_string()),
                node_version: None,
                https_enabled: true,
            })
            .expect("create site");
        assert_eq!(site.domain, "my-app.test");

        let sites = db.list_sites().expect("list sites");
        assert_eq!(sites.len(), 1);

        let updated = db.set_theme(ThemePreference::Light).expect("set theme");
        assert_eq!(updated.theme, ThemePreference::Light);
        assert_eq!(
            db.get_settings().expect("get settings").theme,
            ThemePreference::Light
        );

        db.push_rollback("hosts", "/etc/hosts", "{\"original\":\"\"}")
            .expect("push rollback");
        assert_eq!(db.list_rollbacks().expect("list rollbacks").len(), 1);
    }
}
