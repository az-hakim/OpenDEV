use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::CoreError;
use crate::models::{
    AppSettings, CreateSiteInput, HttpHeader, InstalledRuntime, ProxyRoute, RestartPolicy,
    RollbackEntry, RuntimeKind, ServiceKind, ServiceRecord, ServiceStatus, SiteRecord,
    SiteSnapshot, ThemePreference, WebhookRequest,
};
use crate::profile::{EnvironmentProfile, ProfileImportSummary};
use crate::validate::{is_valid_local_domain, is_valid_proxy_upstream};

/// Thread-safe SQLite store for OpenDEV state, services, sites, settings, and rollbacks.
#[derive(Clone)]
pub struct AppDatabase {
    conn: Arc<Mutex<Connection>>,
}

fn runtime_kind_from_db(raw: &str) -> Result<RuntimeKind, CoreError> {
    Ok(serde_json::from_str(&format!("\"{raw}\""))?)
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

                CREATE TABLE IF NOT EXISTS proxy_routes (
                    id TEXT PRIMARY KEY,
                    domain TEXT NOT NULL UNIQUE,
                    upstream TEXT NOT NULL,
                    created_at TEXT NOT NULL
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

                CREATE TABLE IF NOT EXISTS site_snapshots (
                    id TEXT PRIMARY KEY,
                    site_id TEXT NOT NULL,
                    site_name TEXT NOT NULL,
                    site_path TEXT NOT NULL DEFAULT '',
                    zip_path TEXT NOT NULL,
                    files INTEGER NOT NULL,
                    size_bytes INTEGER NOT NULL,
                    created_at TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS webhook_requests (
                    id TEXT PRIMARY KEY,
                    method TEXT NOT NULL,
                    path TEXT NOT NULL,
                    headers_json TEXT NOT NULL,
                    body TEXT NOT NULL,
                    size INTEGER NOT NULL,
                    received_at TEXT NOT NULL
                );
                "#,
            )?;
            // Migration for databases created before snapshots stored the project path.
            let has_site_path = {
                let mut stmt = conn.prepare("PRAGMA table_info(site_snapshots)")?;
                let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
                let mut found = false;
                for name in names {
                    if name? == "site_path" {
                        found = true;
                    }
                }
                found
            };
            if !has_site_path {
                conn.execute(
                    "ALTER TABLE site_snapshots ADD COLUMN site_path TEXT NOT NULL DEFAULT ''",
                    [],
                )?;
            }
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

    /// Look up a single managed service by id.
    pub fn get_service(&self, id: &str) -> Result<ServiceRecord, CoreError> {
        let services = self.list_services()?;
        services
            .into_iter()
            .find(|service| service.id == id)
            .ok_or_else(|| CoreError::NotFound {
                entity: "service",
                id: id.to_string(),
            })
    }

    /// Reset live status on startup: no child processes survive a restart.
    ///
    /// A service is `stopped` when a runtime of its kind is installed, otherwise
    /// `not_installed`.
    pub fn reconcile_services_on_startup(&self) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE services SET pid = NULL, status = CASE WHEN EXISTS (SELECT 1 FROM runtimes r WHERE r.kind = services.kind) THEN 'stopped' ELSE 'not_installed' END",
                [],
            )?;
            Ok(())
        })
    }

    /// Refresh availability after a runtime is installed or removed; running services stay untouched.
    pub fn refresh_service_availability(&self) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE services SET pid = NULL, status = CASE WHEN EXISTS (SELECT 1 FROM runtimes r WHERE r.kind = services.kind) THEN 'stopped' ELSE 'not_installed' END WHERE status IN ('stopped', 'not_installed', 'error')",
                [],
            )?;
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

    /// Look up a registered site by id.
    pub fn get_site(&self, id: &str) -> Result<SiteRecord, CoreError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, name, domain, path, document_root, php_version, node_version, https_enabled, xdebug_enabled, created_at FROM sites WHERE id = ?1",
                [id],
                |row| {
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
                },
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound {
                entity: "site",
                id: id.to_string(),
            })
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
            let default_tld = self.get_settings()?.default_tld;
            let tld = default_tld
                .trim()
                .trim_start_matches('.')
                .to_ascii_lowercase();
            let tld = if !tld.is_empty()
                && tld.len() <= 63
                && !tld.starts_with('-')
                && !tld.ends_with('-')
                && tld.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                tld
            } else {
                "test".to_string()
            };
            format!(
                "{}.{tld}",
                name.to_lowercase()
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                    .collect::<String>()
            )
        } else {
            input.domain.trim().to_lowercase()
        };
        if !is_valid_local_domain(&domain) {
            return Err(CoreError::Validation(format!(
                "'{domain}' is not a valid local domain"
            )));
        }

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
            let routed: Option<String> = conn
                .query_row(
                    "SELECT upstream FROM proxy_routes WHERE domain = ?1",
                    [&record.domain],
                    |row| row.get(0),
                )
                .optional()?;
            if routed.is_some() {
                return Err(CoreError::Validation(format!(
                    "{} already belongs to a reverse proxy route",
                    record.domain
                )));
            }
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

    /// List reverse-proxy routes ordered by domain.
    pub fn list_proxy_routes(&self) -> Result<Vec<ProxyRoute>, CoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, domain, upstream, created_at FROM proxy_routes ORDER BY domain ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(ProxyRoute {
                    id: row.get(0)?,
                    domain: row.get(1)?,
                    upstream: row.get(2)?,
                    created_at: row.get(3)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(CoreError::from)
        })
    }

    /// Insert a route, or update the upstream when the domain already exists.
    pub fn save_proxy_route(&self, domain: &str, upstream: &str) -> Result<ProxyRoute, CoreError> {
        let domain = domain.trim().to_lowercase();
        let upstream = upstream.trim().to_string();
        if !is_valid_local_domain(&domain) {
            return Err(CoreError::Validation(format!(
                "'{domain}' is not a valid local domain"
            )));
        }
        if !is_valid_proxy_upstream(&upstream) {
            return Err(CoreError::Validation(format!(
                "'{upstream}' is not a localhost http(s) origin with an explicit port"
            )));
        }

        let created_at = Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let site: Option<String> = conn
                .query_row(
                    "SELECT name FROM sites WHERE domain = ?1",
                    [&domain],
                    |row| row.get(0),
                )
                .optional()?;
            if site.is_some() {
                return Err(CoreError::Validation(format!(
                    "{domain} is already used by a site"
                )));
            }

            let existing: Option<String> = conn
                .query_row(
                    "SELECT id FROM proxy_routes WHERE domain = ?1",
                    [&domain],
                    |row| row.get(0),
                )
                .optional()?;
            let id = existing.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

            conn.execute(
                "INSERT INTO proxy_routes (id, domain, upstream, created_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(domain) DO UPDATE SET upstream = excluded.upstream",
                params![&id, &domain, &upstream, &created_at],
            )?;

            Ok(ProxyRoute {
                id,
                domain,
                upstream,
                created_at,
            })
        })
    }

    /// Delete a reverse-proxy route by ID.
    pub fn delete_proxy_route(&self, id: &str) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            let changed = conn.execute("DELETE FROM proxy_routes WHERE id = ?1", [id])?;
            if changed == 0 {
                return Err(CoreError::NotFound {
                    entity: "proxy route",
                    id: id.to_string(),
                });
            }
            Ok(())
        })
    }

    /// Apply a portable environment profile without deleting anything already present.
    ///
    /// Existing site domains are skipped, routes are upserted, and runtime pins only become
    /// defaults when that version is installed locally. The local theme preference is kept.
    pub fn apply_profile(
        &self,
        profile: &EnvironmentProfile,
    ) -> Result<ProfileImportSummary, CoreError> {
        let mut summary = ProfileImportSummary::default();

        let mut settings = profile.settings.clone();
        settings.theme = self.get_settings()?.theme;
        self.save_settings(&settings)?;

        for site in &profile.sites {
            let exists: bool = self.with_conn(|conn| {
                Ok(conn
                    .query_row(
                        "SELECT 1 FROM sites WHERE domain = ?1",
                        [&site.domain],
                        |_| Ok(true),
                    )
                    .optional()?
                    .unwrap_or(false))
            })?;
            if exists {
                summary.sites_skipped += 1;
                continue;
            }
            let input = CreateSiteInput {
                name: site.name.clone(),
                domain: site.domain.clone(),
                path: site.path.clone(),
                document_root: site.document_root.clone(),
                php_version: site.php_version.clone(),
                node_version: site.node_version.clone(),
                https_enabled: site.https_enabled,
            };
            match self.create_site(input) {
                Ok(_) => summary.sites_created += 1,
                // The domain is already claimed by a proxy route.
                Err(CoreError::Validation(_)) => summary.sites_skipped += 1,
                Err(error) => return Err(error),
            }
        }

        for route in &profile.proxy_routes {
            match self.save_proxy_route(&route.domain, &route.upstream) {
                Ok(_) => summary.routes_applied += 1,
                Err(CoreError::Validation(_)) => summary.routes_skipped += 1,
                Err(error) => return Err(error),
            }
        }

        let installed = self.list_runtimes()?;
        for pin in &profile.runtimes {
            match installed
                .iter()
                .find(|runtime| runtime.kind == pin.kind && runtime.version == pin.version)
            {
                Some(runtime) => {
                    self.set_default_runtime(&runtime.id)?;
                    summary.defaults_applied += 1;
                }
                None => {
                    summary
                        .runtimes_missing
                        .push(format!("{} {}", pin.kind.as_str(), pin.version))
                }
            }
        }

        Ok(summary)
    }

    /// Store a captured webhook request, keeping only the newest 200.
    pub fn insert_webhook_request(
        &self,
        method: &str,
        path: &str,
        headers: &[HttpHeader],
        body: &[u8],
    ) -> Result<WebhookRequest, CoreError> {
        let record = WebhookRequest {
            id: uuid::Uuid::new_v4().to_string(),
            method: method.to_string(),
            path: path.to_string(),
            headers: headers.to_vec(),
            body: String::from_utf8_lossy(body).to_string(),
            size: body.len() as u64,
            received_at: Utc::now().to_rfc3339(),
        };
        let headers_json = serde_json::to_string(&record.headers)?;
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO webhook_requests (id, method, path, headers_json, body, size, received_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    record.id,
                    record.method,
                    record.path,
                    headers_json,
                    record.body,
                    record.size,
                    record.received_at
                ],
            )?;
            conn.execute(
                "DELETE FROM webhook_requests WHERE id NOT IN (SELECT id FROM webhook_requests ORDER BY received_at DESC LIMIT 200)",
                [],
            )?;
            Ok(())
        })?;
        Ok(record)
    }

    /// List captured requests newest first.
    pub fn list_webhook_requests(&self, limit: u32) -> Result<Vec<WebhookRequest>, CoreError> {
        let limit = limit.clamp(1, 200);
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, method, path, headers_json, body, size, received_at FROM webhook_requests ORDER BY received_at DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map([limit], |row| {
                let headers_json: String = row.get(3)?;
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    headers_json,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })?;
            let mut requests = Vec::new();
            for row in rows {
                let (id, method, path, headers_json, body, size, received_at) = row?;
                requests.push(WebhookRequest {
                    id,
                    method,
                    path,
                    headers: serde_json::from_str(&headers_json)?,
                    body,
                    size: size.max(0) as u64,
                    received_at,
                });
            }
            Ok(requests)
        })
    }

    /// Delete one captured request.
    pub fn delete_webhook_request(&self, id: &str) -> Result<(), CoreError> {
        let removed = self.with_conn(|conn| {
            Ok(conn.execute("DELETE FROM webhook_requests WHERE id = ?1", [id])?)
        })?;
        if removed == 0 {
            return Err(CoreError::NotFound {
                entity: "webhook request",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    /// Delete every captured request.
    pub fn clear_webhook_requests(&self) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM webhook_requests", [])?;
            Ok(())
        })
    }

    /// Persist snapshot metadata.
    pub fn save_site_snapshot(&self, snapshot: &SiteSnapshot) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO site_snapshots (id, site_id, site_name, site_path, zip_path, files, size_bytes, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    snapshot.id,
                    snapshot.site_id,
                    snapshot.site_name,
                    snapshot.site_path,
                    snapshot.path,
                    snapshot.files,
                    snapshot.size_bytes,
                    snapshot.created_at
                ],
            )?;
            Ok(())
        })
    }

    /// List snapshots newest first.
    pub fn list_site_snapshots(&self) -> Result<Vec<SiteSnapshot>, CoreError> {
        self.with_conn(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, site_id, site_name, site_path, zip_path, files, size_bytes, created_at FROM site_snapshots ORDER BY created_at DESC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(SiteSnapshot {
                    id: row.get(0)?,
                    site_id: row.get(1)?,
                    site_name: row.get(2)?,
                    site_path: row.get(3)?,
                    path: row.get(4)?,
                    files: row.get::<_, i64>(5)?.max(0) as u64,
                    size_bytes: row.get::<_, i64>(6)?.max(0) as u64,
                    created_at: row.get(7)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>().map_err(CoreError::from)
        })
    }

    /// Look up one snapshot by id.
    pub fn find_site_snapshot(&self, id: &str) -> Result<SiteSnapshot, CoreError> {
        self.with_conn(|conn| {
            conn.query_row(
                "SELECT id, site_id, site_name, site_path, zip_path, files, size_bytes, created_at FROM site_snapshots WHERE id = ?1",
                [id],
                |row| {
                    Ok(SiteSnapshot {
                        id: row.get(0)?,
                        site_id: row.get(1)?,
                        site_name: row.get(2)?,
                        site_path: row.get(3)?,
                        path: row.get(4)?,
                        files: row.get::<_, i64>(5)?.max(0) as u64,
                        size_bytes: row.get::<_, i64>(6)?.max(0) as u64,
                        created_at: row.get(7)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound {
                entity: "site snapshot",
                id: id.to_string(),
            })
        })
    }

    /// Delete snapshot metadata (the caller removes the zip file).
    pub fn delete_site_snapshot(&self, id: &str) -> Result<(), CoreError> {
        let removed = self.with_conn(|conn| {
            Ok(conn.execute("DELETE FROM site_snapshots WHERE id = ?1", [id])?)
        })?;
        if removed == 0 {
            return Err(CoreError::NotFound {
                entity: "site snapshot",
                id: id.to_string(),
            });
        }
        Ok(())
    }

    /// Look up a single installed runtime by id.
    pub fn find_runtime(&self, id: &str) -> Result<InstalledRuntime, CoreError> {
        let row: Option<(String, String, String, String, String, bool, String)> =
            self.with_conn(|conn| {
                Ok(conn
                    .query_row(
                        "SELECT id, kind, version, install_path, sha256, is_default, installed_at FROM runtimes WHERE id = ?1",
                        [id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, String>(3)?,
                                row.get::<_, String>(4)?,
                                row.get::<_, i64>(5)? != 0,
                                row.get::<_, String>(6)?,
                            ))
                        },
                    )
                    .optional()?)
            })?;
        let Some((id, kind_raw, version, install_path, sha256, is_default, installed_at)) = row
        else {
            return Err(CoreError::NotFound {
                entity: "runtime",
                id: id.to_string(),
            });
        };
        Ok(InstalledRuntime {
            id,
            kind: runtime_kind_from_db(&kind_raw)?,
            version,
            install_path,
            sha256,
            is_default,
            installed_at,
        })
    }

    /// Insert or replace an installed runtime record.
    pub fn upsert_runtime(&self, runtime: &InstalledRuntime) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO runtimes (id, kind, version, install_path, sha256, is_default, installed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                     kind = excluded.kind,
                     version = excluded.version,
                     install_path = excluded.install_path,
                     sha256 = excluded.sha256,
                     is_default = excluded.is_default,
                     installed_at = excluded.installed_at",
                params![
                    runtime.id,
                    runtime.kind.as_str(),
                    runtime.version,
                    runtime.install_path,
                    runtime.sha256,
                    i64::from(runtime.is_default),
                    runtime.installed_at,
                ],
            )?;
            Ok(())
        })
    }

    /// Delete an installed runtime record, promoting another version of the same kind when needed.
    pub fn delete_runtime(&self, id: &str) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            let kind: Option<String> = conn
                .query_row("SELECT kind FROM runtimes WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            let Some(kind) = kind else {
                return Err(CoreError::NotFound {
                    entity: "runtime",
                    id: id.to_string(),
                });
            };
            let tx = conn.unchecked_transaction()?;
            tx.execute("DELETE FROM runtimes WHERE id = ?1", [id])?;
            let has_default: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM runtimes WHERE kind = ?1 AND is_default = 1)",
                [&kind],
                |row| row.get::<_, i64>(0),
            )? != 0;
            if !has_default {
                let replacement: Option<String> = tx
                    .query_row(
                        "SELECT id FROM runtimes WHERE kind = ?1 ORDER BY version DESC LIMIT 1",
                        [&kind],
                        |row| row.get(0),
                    )
                    .optional()?;
                if let Some(replacement) = replacement {
                    tx.execute(
                        "UPDATE runtimes SET is_default = 1 WHERE id = ?1",
                        [&replacement],
                    )?;
                }
            }
            tx.commit()?;
            Ok(())
        })
    }

    /// Mark `id` as the default version for its runtime kind.
    pub fn set_default_runtime(&self, id: &str) -> Result<(), CoreError> {
        self.with_conn(|conn| {
            let kind: Option<String> = conn
                .query_row("SELECT kind FROM runtimes WHERE id = ?1", [id], |row| {
                    row.get(0)
                })
                .optional()?;
            let Some(kind) = kind else {
                return Err(CoreError::NotFound {
                    entity: "runtime",
                    id: id.to_string(),
                });
            };
            let tx = conn.unchecked_transaction()?;
            tx.execute(
                "UPDATE runtimes SET is_default = 0 WHERE kind = ?1",
                [&kind],
            )?;
            tx.execute("UPDATE runtimes SET is_default = 1 WHERE id = ?1", [id])?;
            tx.commit()?;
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
                let kind = runtime_kind_from_db(&kind_raw)?;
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
        let tld = settings.default_tld.trim().trim_start_matches('.');
        if tld.is_empty()
            || tld.len() > 63
            || tld.starts_with('-')
            || tld.ends_with('-')
            || !tld.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(CoreError::Validation(format!(
                "'{}' is not a valid default TLD",
                settings.default_tld
            )));
        }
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

    #[test]
    fn runtime_records_upsert_default_and_delete() {
        let db = AppDatabase::open_in_memory().expect("open memory db");
        let php = InstalledRuntime {
            id: "php-8.4.23-linux-x86_64".to_string(),
            kind: RuntimeKind::Php,
            version: "8.4.23".to_string(),
            install_path: "/tmp/php-8.4.23".to_string(),
            sha256: "a".repeat(64),
            is_default: false,
            installed_at: "2026-12-07T00:00:00Z".to_string(),
        };
        let newer = InstalledRuntime {
            id: "php-8.4.24-linux-x86_64".to_string(),
            version: "8.4.24".to_string(),
            ..php.clone()
        };
        db.upsert_runtime(&php).expect("upsert runtime");
        db.upsert_runtime(&newer).expect("upsert newer runtime");
        assert_eq!(db.list_runtimes().expect("list runtimes").len(), 2);

        db.set_default_runtime(&newer.id).expect("set default");
        assert!(db.find_runtime(&newer.id).expect("find newer").is_default);
        assert!(!db.find_runtime(&php.id).expect("find php").is_default);

        db.delete_runtime(&php.id).expect("delete runtime");
        assert_eq!(db.list_runtimes().expect("list runtimes").len(), 1);
        assert!(matches!(
            db.delete_runtime(&php.id),
            Err(CoreError::NotFound { .. })
        ));
    }

    #[test]
    fn deleting_the_default_runtime_promotes_another_version() {
        let db = AppDatabase::open_in_memory().expect("db");
        let old = InstalledRuntime {
            id: "php-8.3-linux-x86_64".to_string(),
            kind: RuntimeKind::Php,
            version: "8.3.0".to_string(),
            install_path: "/runtimes/php/8.3.0".to_string(),
            sha256: "a".repeat(64),
            is_default: false,
            installed_at: "2026-12-07T00:00:00Z".to_string(),
        };
        let new = InstalledRuntime {
            id: "php-8.4-linux-x86_64".to_string(),
            version: "8.4.0".to_string(),
            is_default: true,
            ..old.clone()
        };
        db.upsert_runtime(&old).expect("insert old");
        db.upsert_runtime(&new).expect("insert new");

        db.delete_runtime(&new.id).expect("delete default");
        let remaining = db.list_runtimes().expect("list");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, old.id);
        assert!(remaining[0].is_default, "survivor becomes default");
    }

    #[test]
    fn rejects_invalid_domains_upstreams_and_tlds() {
        let db = AppDatabase::open_in_memory().expect("open memory db");
        let bad_site = CreateSiteInput {
            name: "Bad".to_string(),
            domain: "bad.test\nfile_server".to_string(),
            path: "/tmp/bad".to_string(),
            document_root: ".".to_string(),
            php_version: None,
            node_version: None,
            https_enabled: true,
        };
        assert!(matches!(
            db.create_site(bad_site),
            Err(CoreError::Validation(_))
        ));
        assert!(matches!(
            db.save_proxy_route("bad.test\n}", "http://127.0.0.1:3000"),
            Err(CoreError::Validation(_))
        ));
        assert!(matches!(
            db.save_proxy_route("api.test", "http://example.com:3000"),
            Err(CoreError::Validation(_))
        ));

        let mut settings = db.get_settings().expect("settings");
        settings.default_tld = "bad tld".to_string();
        assert!(matches!(
            db.save_settings(&settings),
            Err(CoreError::Validation(_))
        ));

        settings.default_tld = "localhost".to_string();
        db.save_settings(&settings).expect("valid tld");
        let site = db
            .create_site(CreateSiteInput {
                name: "Shop".to_string(),
                domain: String::new(),
                path: "/tmp/shop".to_string(),
                document_root: ".".to_string(),
                php_version: None,
                node_version: None,
                https_enabled: true,
            })
            .expect("site with default tld");
        assert_eq!(site.domain, "shop.localhost");
    }

    #[test]
    fn proxy_routes_upsert_and_stay_distinct_from_sites() {
        let db = AppDatabase::open_in_memory().expect("open memory db");
        let route = db
            .save_proxy_route("api.test", "http://127.0.0.1:3000")
            .expect("save route");
        let updated = db
            .save_proxy_route("API.test", "http://127.0.0.1:4000")
            .expect("update route");
        assert_eq!(updated.id, route.id);
        let routes = db.list_proxy_routes().expect("list routes");
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].upstream, "http://127.0.0.1:4000");

        let site = db
            .create_site(CreateSiteInput {
                name: "Web".to_string(),
                domain: "web.test".to_string(),
                path: "/tmp/web".to_string(),
                document_root: ".".to_string(),
                php_version: None,
                node_version: Some("22".to_string()),
                https_enabled: true,
            })
            .expect("create site");
        assert!(matches!(
            db.create_site(CreateSiteInput {
                name: "API".to_string(),
                domain: "api.test".to_string(),
                path: "/tmp/api".to_string(),
                document_root: ".".to_string(),
                php_version: None,
                node_version: None,
                https_enabled: true,
            }),
            Err(CoreError::Validation(_))
        ));
        assert_eq!(db.get_site(&site.id).expect("get site").domain, "web.test");
        assert!(matches!(
            db.get_site("missing"),
            Err(CoreError::NotFound { .. })
        ));
        assert!(matches!(
            db.save_proxy_route(&site.domain, "http://127.0.0.1:5000"),
            Err(CoreError::Validation(_))
        ));

        db.delete_proxy_route(&route.id).expect("delete route");
        assert!(db.list_proxy_routes().expect("list routes").is_empty());
        assert_eq!(db.list_sites().expect("list sites").len(), 1);
        assert!(matches!(
            db.delete_proxy_route(&route.id),
            Err(CoreError::NotFound { .. })
        ));
    }

    #[test]
    fn profile_import_recreates_environment_without_duplicates() {
        let source = AppDatabase::open_in_memory().expect("source db");
        source
            .create_site(CreateSiteInput {
                name: "Shop".to_string(),
                domain: "shop.test".to_string(),
                path: "/srv/shop".to_string(),
                document_root: "public".to_string(),
                php_version: Some("8.4.23".to_string()),
                node_version: None,
                https_enabled: true,
            })
            .expect("create site");
        source
            .save_proxy_route("api.test", "http://127.0.0.1:3000")
            .expect("save route");
        let php = InstalledRuntime {
            id: "php-8.4.23-linux-x86_64".to_string(),
            kind: RuntimeKind::Php,
            version: "8.4.23".to_string(),
            install_path: "/runtimes/php/8.4.23".to_string(),
            sha256: "a".repeat(64),
            is_default: false,
            installed_at: "2026-12-07T00:00:00Z".to_string(),
        };
        source.upsert_runtime(&php).expect("upsert runtime");
        source.set_default_runtime(&php.id).expect("set default");

        let profile = EnvironmentProfile::from_state(
            source.get_settings().expect("settings"),
            &source.list_sites().expect("sites"),
            &source.list_proxy_routes().expect("routes"),
            &source.list_runtimes().expect("runtimes"),
        );

        let target = AppDatabase::open_in_memory().expect("target db");
        let first = target.apply_profile(&profile).expect("import profile");
        assert_eq!(first.sites_created, 1);
        assert_eq!(first.routes_applied, 1);
        assert_eq!(first.defaults_applied, 0);
        assert_eq!(first.runtimes_missing, vec!["php 8.4.23".to_string()]);

        target.upsert_runtime(&php).expect("upsert runtime");
        let second = target.apply_profile(&profile).expect("re-import profile");
        assert_eq!(second.sites_created, 0);
        assert_eq!(second.sites_skipped, 1);
        assert_eq!(second.routes_applied, 1);
        assert_eq!(second.defaults_applied, 1);
        assert!(target.find_runtime(&php.id).expect("runtime").is_default);
        assert_eq!(target.list_sites().expect("sites").len(), 1);
    }

    #[test]
    fn stores_and_trims_webhook_requests() {
        let db = AppDatabase::open_in_memory().expect("db");
        let headers = vec![HttpHeader {
            name: "Content-Type".to_string(),
            value: "application/json".to_string(),
        }];
        db.insert_webhook_request("POST", "/hook", &headers, b"{}")
            .expect("insert");
        let stored = db.list_webhook_requests(10).expect("list");
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].method, "POST");
        assert_eq!(stored[0].size, 2);
        assert_eq!(stored[0].headers[0].name, "Content-Type");

        db.delete_webhook_request(&stored[0].id).expect("delete");
        assert!(db.list_webhook_requests(10).expect("list").is_empty());
        assert!(matches!(
            db.delete_webhook_request("missing"),
            Err(CoreError::NotFound { .. })
        ));

        for index in 0..205 {
            db.insert_webhook_request("GET", &format!("/{index}"), &[], b"")
                .expect("insert");
        }
        let trimmed = db.list_webhook_requests(200).expect("list");
        assert_eq!(trimmed.len(), 200, "retention keeps the newest 200");
        db.clear_webhook_requests().expect("clear");
        assert!(db.list_webhook_requests(10).expect("list").is_empty());
    }

    #[test]
    fn reconciles_service_status_with_installed_runtimes() {
        let db = AppDatabase::open_in_memory().expect("db");
        let caddy = db.get_service("caddy").expect("seeded caddy");
        assert_eq!(caddy.status, ServiceStatus::NotInstalled);

        db.update_service_runtime("caddy", ServiceStatus::Running, Some(4242), None)
            .expect("mark running");
        db.reconcile_services_on_startup().expect("reconcile");
        let caddy = db.get_service("caddy").expect("caddy");
        assert_eq!(caddy.status, ServiceStatus::NotInstalled);
        assert_eq!(caddy.pid, None);

        let runtime = InstalledRuntime {
            id: "caddy-2.11.9-linux-x86_64".to_string(),
            kind: RuntimeKind::Caddy,
            version: "2.11.9".to_string(),
            install_path: "/runtimes/caddy/2.11.9".to_string(),
            sha256: "b".repeat(64),
            is_default: true,
            installed_at: "2026-12-17T00:00:00Z".to_string(),
        };
        db.upsert_runtime(&runtime).expect("install runtime");
        db.refresh_service_availability().expect("refresh");
        let caddy = db.get_service("caddy").expect("caddy");
        assert_eq!(caddy.status, ServiceStatus::Stopped);

        db.update_service_runtime("caddy", ServiceStatus::Running, Some(99), None)
            .expect("mark running");
        db.refresh_service_availability()
            .expect("refresh while running");
        assert_eq!(
            db.get_service("caddy").expect("caddy").status,
            ServiceStatus::Running,
            "refreshing availability must not hide a live child"
        );

        db.delete_runtime(&runtime.id).expect("uninstall runtime");
        db.update_service_runtime("caddy", ServiceStatus::Stopped, None, None)
            .expect("stopped after uninstall");
        db.refresh_service_availability()
            .expect("refresh after uninstall");
        assert_eq!(
            db.get_service("caddy").expect("caddy").status,
            ServiceStatus::NotInstalled
        );
    }

    #[test]
    fn stores_and_deletes_snapshot_metadata() {
        let db = AppDatabase::open_in_memory().expect("db");
        let snapshot = SiteSnapshot {
            id: "snap-1".to_string(),
            site_id: "site-1".to_string(),
            site_name: "Shop".to_string(),
            site_path: "/srv/shop".to_string(),
            path: "/backups/snapshots/shop.zip".to_string(),
            files: 12,
            size_bytes: 2048,
            created_at: "2026-12-16T00:00:00Z".to_string(),
        };
        db.save_site_snapshot(&snapshot).expect("save");
        let listed = db.list_site_snapshots().expect("list");
        assert_eq!(listed, vec![snapshot.clone()]);
        assert_eq!(db.find_site_snapshot("snap-1").expect("find").files, 12);
        db.delete_site_snapshot("snap-1").expect("delete");
        assert!(db.list_site_snapshots().expect("list").is_empty());
        assert!(matches!(
            db.delete_site_snapshot("snap-1"),
            Err(CoreError::NotFound { .. })
        ));
    }
}
