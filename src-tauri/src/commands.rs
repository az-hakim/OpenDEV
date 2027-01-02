use devpanel_core::{
    create_site_zip, detect_document_root, is_valid_env_key, is_valid_env_value, merge_env_file,
    new_snapshot_id, restore_site_zip, slugify, validate_git_url, write_env_file, AppInfo,
    AppSettings, CoreError, CreateSiteInput, Diagnostic, DiagnosticSeverity, EnvFile, EnvVariable,
    EnvironmentProfile, HttpHeader, HttpRequestInput, HttpResponseOutput, InstalledRuntime,
    IpcError, ListeningPort, LogEntry, ProfileImportSummary, ProxyRoute, ServiceRecord,
    ServiceStatus, SiteEnvFile, SiteRecord, SiteSnapshot, SnapshotSummary, SystemHealth,
    ThemePreference, WebhookRequest, WebhookStatus, PROFILE_FILE_NAME,
};
use devpanel_db::{default_connection_info, DbConnectionInfo, DbEngine};
use devpanel_net::{generate_caddyfile, validate_proxy_route};
use devpanel_platform::ports::{
    kill_process as terminate_process, list_listening_ports as scan_listening_ports,
};
use devpanel_runtimes::{install_artifact, ManifestArtifact, RuntimeManifest};
use tauri::{AppHandle, State};
use tauri_specta::Event;

use crate::events::{RuntimeInstallProgressEvent, ServiceStatusChangedEvent};
use crate::state::{collect_health_snapshot, AppState};

/// Return application metadata and resolved OS paths.
#[tauri::command]
#[specta::specta]
pub async fn get_app_info(state: State<'_, AppState>) -> Result<AppInfo, IpcError> {
    Ok(AppInfo {
        name: "OpenDEV".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: state.os,
        data_dir: state.paths.data_dir().to_string_lossy().to_string(),
        config_dir: state.paths.config_dir().to_string_lossy().to_string(),
        db_path: state.paths.db_path().to_string_lossy().to_string(),
    })
}

/// Return a live host telemetry snapshot for the Overview dashboard.
#[tauri::command]
#[specta::specta]
pub async fn get_system_health(state: State<'_, AppState>) -> Result<SystemHealth, IpcError> {
    let db = state.db.clone();
    let sys = state.sys.clone();
    let os = state.os;

    tokio::task::spawn_blocking(move || collect_health_snapshot(&db, os, &sys))
        .await
        .map_err(|e| IpcError::new("TELEMETRY_ERROR", e.to_string()))
}

/// List all registered managed services.
#[tauri::command]
#[specta::specta]
pub async fn list_services(state: State<'_, AppState>) -> Result<Vec<ServiceRecord>, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_services())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Toggle `auto_start` for a managed service.
#[tauri::command]
#[specta::specta]
pub async fn set_service_auto_start(
    state: State<'_, AppState>,
    service_id: String,
    auto_start: bool,
) -> Result<(), IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.set_service_auto_start(&service_id, auto_start))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Start the installed runtime for a managed service.
#[tauri::command]
#[specta::specta]
pub async fn start_service(
    app: AppHandle,
    state: State<'_, AppState>,
    service_id: String,
) -> Result<u32, IpcError> {
    crate::services::start_service(&app, state.inner(), &service_id).await
}

/// Stop a running supervised process cleanly.
#[tauri::command]
#[specta::specta]
pub async fn stop_supervised_service(
    app: AppHandle,
    state: State<'_, AppState>,
    service_id: String,
) -> Result<(), IpcError> {
    state
        .supervisor
        .stop_process(&service_id)
        .await
        .map_err(|e| IpcError::new("SUPERVISOR_ERROR", e.to_string()))?;

    let _ = ServiceStatusChangedEvent {
        service_id,
        status: ServiceStatus::Stopped,
        pid: None,
    }
    .emit(&app);

    Ok(())
}

/// Fetch recent buffered logs (optionally filtered by `service_id`).
#[tauri::command]
#[specta::specta]
pub async fn get_recent_logs(
    state: State<'_, AppState>,
    service_id: Option<String>,
    limit: u32,
) -> Result<Vec<LogEntry>, IpcError> {
    let entries = state
        .supervisor
        .recent_logs(service_id.as_deref(), limit as usize)
        .await;
    Ok(entries)
}

/// List all registered local sites.
#[tauri::command]
#[specta::specta]
pub async fn list_sites(state: State<'_, AppState>) -> Result<Vec<SiteRecord>, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_sites())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Register a new local site.
#[tauri::command]
#[specta::specta]
pub async fn create_site(
    state: State<'_, AppState>,
    input: CreateSiteInput,
) -> Result<SiteRecord, IpcError> {
    let db = state.db.clone();
    let site = tokio::task::spawn_blocking(move || db.create_site(input))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    crate::services::sync_caddy_config(state.inner()).await;
    Ok(site)
}

/// Delete a local site by ID.
#[tauri::command]
#[specta::specta]
pub async fn delete_site(state: State<'_, AppState>, site_id: String) -> Result<(), IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.delete_site(&site_id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    crate::services::sync_caddy_config(state.inner()).await;
    Ok(())
}

/// Preview the generated Caddyfile configuration for all registered sites and proxy routes.
#[tauri::command]
#[specta::specta]
pub async fn preview_caddyfile(state: State<'_, AppState>) -> Result<String, IpcError> {
    let db = state.db.clone();
    let (sites, routes) = tokio::task::spawn_blocking(move || {
        Ok::<_, CoreError>((db.list_sites()?, db.list_proxy_routes()?))
    })
    .await
    .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
    .map_err(IpcError::from)?;
    Ok(generate_caddyfile(
        &sites,
        &routes,
        crate::services::CADDY_HTTP_PORT,
        crate::services::CADDY_HTTPS_PORT,
    ))
}

/// List installed runtimes stored in SQLite.
#[tauri::command]
#[specta::specta]
pub async fn list_installed_runtimes(
    state: State<'_, AppState>,
) -> Result<Vec<InstalledRuntime>, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_runtimes())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Return quick-connect info for the local database engines.
#[tauri::command]
#[specta::specta]
pub async fn list_database_connections() -> Result<Vec<DbConnectionInfo>, IpcError> {
    Ok(vec![
        default_connection_info(DbEngine::MariaDb, 3306),
        default_connection_info(DbEngine::Postgres, 5432),
        default_connection_info(DbEngine::Redis, 6379),
    ])
}

/// Load global application settings.
#[tauri::command]
#[specta::specta]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.get_settings())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Save global application settings.
#[tauri::command]
#[specta::specta]
pub async fn save_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, IpcError> {
    let db = state.db.clone();
    let to_save = settings.clone();
    tokio::task::spawn_blocking(move || db.save_settings(&to_save))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    Ok(settings)
}

/// Update UI color theme preference.
#[tauri::command]
#[specta::specta]
pub async fn set_theme(
    state: State<'_, AppState>,
    theme: ThemePreference,
) -> Result<AppSettings, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.set_theme(theme))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

fn load_manifest(state: &AppState) -> Result<RuntimeManifest, IpcError> {
    RuntimeManifest::load_or_builtin(&state.paths.runtimes_dir().join("manifest.json"))
        .map_err(|e| IpcError::new("MANIFEST_ERROR", e.to_string()))
}

/// List runtime artifacts available for this OS and CPU architecture.
#[tauri::command]
#[specta::specta]
pub async fn get_available_runtimes(
    state: State<'_, AppState>,
) -> Result<Vec<ManifestArtifact>, IpcError> {
    let manifest = load_manifest(state.inner())?;
    Ok(manifest
        .for_platform(state.os, std::env::consts::ARCH)
        .into_iter()
        .cloned()
        .collect())
}

/// Download, SHA-256 verify, extract, and record a runtime artifact.
#[tauri::command]
#[specta::specta]
pub async fn install_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: devpanel_core::RuntimeKind,
    version: String,
) -> Result<InstalledRuntime, IpcError> {
    let artifact = load_manifest(state.inner())?
        .for_platform(state.os, std::env::consts::ARCH)
        .into_iter()
        .find(|a| a.kind == kind && a.version == version)
        .cloned()
        .ok_or_else(|| {
            IpcError::new(
                "ARTIFACT_NOT_FOUND",
                format!(
                    "{} {version} is not available for this platform",
                    kind.as_str()
                ),
            )
        })?;

    let handle = app.clone();
    let event_id = artifact.id();
    let runtime = install_artifact(
        &state.paths.runtimes_dir(),
        &artifact,
        move |downloaded, total| {
            let _ = RuntimeInstallProgressEvent {
                artifact_id: event_id.clone(),
                downloaded_bytes: downloaded,
                total_bytes: total,
            }
            .emit(&handle);
        },
    )
    .await
    .map_err(|e| IpcError::new("INSTALL_ERROR", e.to_string()))?;

    let db = state.db.clone();
    let cleanup_db = state.db.clone();
    let installed_id = runtime.id.clone();
    let installed_path = std::path::PathBuf::from(&runtime.install_path);
    let record = runtime;
    let saved = tokio::task::spawn_blocking(move || -> Result<InstalledRuntime, CoreError> {
        db.upsert_runtime(&record)?;
        let has_default = db
            .list_runtimes()?
            .iter()
            .any(|r| r.kind == record.kind && r.is_default);
        if !has_default {
            db.set_default_runtime(&record.id)?;
        }
        db.refresh_service_availability()?;
        db.find_runtime(&record.id)
    })
    .await
    .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?;

    match saved {
        Ok(runtime) => Ok(runtime),
        Err(error) => {
            // Never leave an unpacked runtime that SQLite does not know about.
            let recorded = cleanup_db.find_runtime(&installed_id).is_ok();
            if !recorded {
                let _ = tokio::fs::remove_dir_all(&installed_path).await;
            }
            Err(IpcError::from(error))
        }
    }
}

/// Delete an installed runtime from disk and SQLite.
#[tauri::command]
#[specta::specta]
pub async fn uninstall_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    runtime_id: String,
) -> Result<(), IpcError> {
    let db = state.db.clone();
    let lookup = db.clone();
    let lookup_id = runtime_id.clone();
    let runtime = tokio::task::spawn_blocking(move || lookup.find_runtime(&lookup_id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;

    if let Some(service_id) = crate::services::service_id_for_runtime(runtime.kind) {
        if state.supervisor.is_running(service_id).await {
            let _ = state.supervisor.stop_process(service_id).await;
        }
    }

    let install_path = std::path::PathBuf::from(&runtime.install_path);
    if install_path.exists() {
        let runtimes_root = state.paths.runtimes_dir();
        let root = runtimes_root
            .canonicalize()
            .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
        let target = install_path
            .canonicalize()
            .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
        if target == root || !target.starts_with(&root) {
            return Err(IpcError::new(
                "INVALID_INSTALL_PATH",
                format!(
                    "refusing to remove {} because it is outside the runtimes directory",
                    install_path.display()
                ),
            ));
        }
        tokio::fs::remove_dir_all(&target)
            .await
            .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
    }

    let kind = runtime.kind;
    let service_id = crate::services::service_id_for_runtime(kind);
    tokio::task::spawn_blocking(move || -> Result<(), CoreError> {
        db.delete_runtime(&runtime_id)?;
        db.refresh_service_availability()
    })
    .await
    .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
    .map_err(IpcError::from)?;

    if let Some(service_id) = service_id {
        let lookup_db = state.db.clone();
        let sid = service_id.to_string();
        if let Ok(services) = tokio::task::spawn_blocking(move || lookup_db.list_services()).await {
            if let Ok(service) = services.and_then(|list| {
                list.into_iter()
                    .find(|svc| svc.id == sid)
                    .ok_or(CoreError::NotFound {
                        entity: "service",
                        id: sid,
                    })
            }) {
                let _ = ServiceStatusChangedEvent {
                    service_id: service.id.clone(),
                    status: service.status,
                    pid: service.pid,
                }
                .emit(&app);
            }
        }
    }
    Ok(())
}

/// Mark an installed runtime as the default version for its kind.
#[tauri::command]
#[specta::specta]
pub async fn set_default_runtime(
    state: State<'_, AppState>,
    runtime_id: String,
) -> Result<(), IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.set_default_runtime(&runtime_id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// List every TCP port currently listening on the host.
#[tauri::command]
#[specta::specta]
pub async fn list_listening_ports() -> Result<Vec<ListeningPort>, IpcError> {
    tokio::task::spawn_blocking(scan_listening_ports)
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(|e| IpcError::new("PORT_SCAN_ERROR", e.to_string()))
}

/// Terminate the process holding a port.
#[tauri::command]
#[specta::specta]
pub async fn kill_port_process(pid: u32) -> Result<(), IpcError> {
    tokio::task::spawn_blocking(move || terminate_process(pid))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(|e| IpcError::new("KILL_ERROR", e.to_string()))
}

/// List reverse-proxy routes for non-PHP/Node upstreams.
#[tauri::command]
#[specta::specta]
pub async fn list_proxy_routes(state: State<'_, AppState>) -> Result<Vec<ProxyRoute>, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_proxy_routes())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Create or update a reverse-proxy route from a local domain to a localhost upstream.
#[tauri::command]
#[specta::specta]
pub async fn save_proxy_route(
    state: State<'_, AppState>,
    domain: String,
    upstream: String,
) -> Result<ProxyRoute, IpcError> {
    validate_proxy_route(&domain, &upstream)
        .map_err(|e| IpcError::new("VALIDATION_ERROR", e.to_string()))?;
    let db = state.db.clone();
    let route = tokio::task::spawn_blocking(move || db.save_proxy_route(&domain, &upstream))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    crate::services::sync_caddy_config(state.inner()).await;
    Ok(route)
}

/// Delete a reverse-proxy route.
#[tauri::command]
#[specta::specta]
pub async fn delete_proxy_route(
    state: State<'_, AppState>,
    route_id: String,
) -> Result<(), IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.delete_proxy_route(&route_id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    crate::services::sync_caddy_config(state.inner()).await;
    Ok(())
}

/// Largest response body the built-in HTTP client returns to the UI.
const MAX_HTTP_BODY_BYTES: usize = 1_048_576;
const HTTP_TRUNCATION_NOTICE: &str = "\n\n… response truncated at 1 MB";

/// Read at most `MAX_HTTP_BODY_BYTES` from the response stream instead of buffering the whole body.
async fn read_capped_body(response: reqwest::Response) -> Result<String, reqwest::Error> {
    let mut response = response;
    let mut bytes = Vec::new();
    let mut truncated = false;
    while let Some(chunk) = response.chunk().await? {
        let remaining = MAX_HTTP_BODY_BYTES.saturating_sub(bytes.len());
        if chunk.len() > remaining {
            bytes.extend_from_slice(&chunk[..remaining]);
            truncated = true;
            break;
        }
        bytes.extend_from_slice(&chunk);
    }
    let mut body = String::from_utf8_lossy(&bytes).to_string();
    if truncated {
        body.push_str(HTTP_TRUNCATION_NOTICE);
    }
    Ok(body)
}

/// Send an HTTP request from the built-in client and return the response.
#[tauri::command]
#[specta::specta]
pub async fn send_http_request(input: HttpRequestInput) -> Result<HttpResponseOutput, IpcError> {
    let method = reqwest::Method::from_bytes(input.method.trim().to_uppercase().as_bytes())
        .map_err(|_| {
            IpcError::new(
                "INVALID_METHOD",
                format!("'{}' is not a valid HTTP method", input.method),
            )
        })?;
    let url = reqwest::Url::parse(input.url.trim())
        .map_err(|e| IpcError::new("INVALID_URL", e.to_string()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(IpcError::new(
            "INVALID_URL",
            "only http:// and https:// URLs are supported".to_string(),
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent(concat!("OpenDEV-HTTP-Client/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| IpcError::new("HTTP_ERROR", e.to_string()))?;

    let mut request = client.request(method, url);
    for header in &input.headers {
        let name = header.name.trim();
        if name.is_empty() {
            continue;
        }
        request = request.header(name, header.value.as_str());
    }
    if let Some(body) = input.body {
        request = request.body(body);
    }

    let started = std::time::Instant::now();
    let response = request
        .send()
        .await
        .map_err(|e| IpcError::new("HTTP_ERROR", e.to_string()))?;
    let status = response.status();
    let headers = response
        .headers()
        .iter()
        .map(|(name, value)| HttpHeader {
            name: name.to_string(),
            value: String::from_utf8_lossy(value.as_bytes()).to_string(),
        })
        .collect();
    let body = read_capped_body(response)
        .await
        .map_err(|e| IpcError::new("HTTP_ERROR", e.to_string()))?;

    Ok(HttpResponseOutput {
        status: status.as_u16(),
        headers,
        body,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

/// Diagnose site roots, DNS resolution, proxy upstreams, and installed runtimes.
#[tauri::command]
#[specta::specta]
pub async fn run_config_doctor(state: State<'_, AppState>) -> Result<Vec<Diagnostic>, IpcError> {
    let db = state.db.clone();
    let (sites, routes, runtimes) = tokio::task::spawn_blocking(move || {
        Ok::<_, CoreError>((
            db.list_sites()?,
            db.list_proxy_routes()?,
            db.list_runtimes()?,
        ))
    })
    .await
    .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
    .map_err(IpcError::from)?;

    let mut diagnostics = Vec::new();

    for site in &sites {
        let root = std::path::Path::new(&site.path).join(&site.document_root);
        if root.is_dir() {
            diagnostics.push(Diagnostic {
                id: format!("site-root-{}", site.id),
                severity: DiagnosticSeverity::Ok,
                title: format!("{} document root exists", site.name),
                detail: root.display().to_string(),
            });
        } else {
            diagnostics.push(Diagnostic {
                id: format!("site-root-{}", site.id),
                severity: DiagnosticSeverity::Error,
                title: format!("{} document root is missing", site.name),
                detail: format!(
                    "{} does not exist. Fix the site path in Sites.",
                    root.display()
                ),
            });
        }

        let lookup = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            tokio::net::lookup_host((site.domain.as_str(), 80)),
        )
        .await;
        let loopback = match lookup {
            Ok(Ok(addrs)) => {
                let mut any = false;
                let mut all_loopback = true;
                for addr in addrs {
                    any = true;
                    all_loopback &= addr.ip().is_loopback();
                }
                any && all_loopback
            }
            _ => false,
        };
        diagnostics.push(Diagnostic {
            id: format!("site-dns-{}", site.id),
            severity: if loopback {
                DiagnosticSeverity::Ok
            } else {
                DiagnosticSeverity::Warning
            },
            title: format!("{} DNS for {}", if loopback { "resolves" } else { "does not resolve" }, site.domain),
            detail: if loopback {
                "Resolves to localhost.".to_string()
            } else {
                format!(
                    "{} does not resolve to 127.0.0.1. Point it at 127.0.0.1 (hosts file or local DNS) to reach Caddy.",
                    site.domain
                )
            },
        });
    }

    for route in &routes {
        let authority = route
            .upstream
            .trim_start_matches("http://")
            .trim_start_matches("https://");
        let reachable = tokio::time::timeout(
            std::time::Duration::from_millis(750),
            tokio::net::TcpStream::connect(authority),
        )
        .await
        .map(|result| result.is_ok())
        .unwrap_or(false);
        diagnostics.push(Diagnostic {
            id: format!("route-upstream-{}", route.id),
            severity: if reachable {
                DiagnosticSeverity::Ok
            } else {
                DiagnosticSeverity::Warning
            },
            title: format!(
                "{} upstream {}",
                route.domain,
                if reachable {
                    "is reachable"
                } else {
                    "is not accepting connections"
                }
            ),
            detail: route.upstream.clone(),
        });
    }

    for runtime in &runtimes {
        let exists = std::path::Path::new(&runtime.install_path).is_dir();
        diagnostics.push(Diagnostic {
            id: format!("runtime-{}", runtime.id),
            severity: if exists {
                DiagnosticSeverity::Ok
            } else {
                DiagnosticSeverity::Error
            },
            title: format!(
                "{:?} {} {} on disk",
                runtime.kind,
                runtime.version,
                if exists { "is installed" } else { "is missing" }
            ),
            detail: runtime.install_path.clone(),
        });
    }

    if sites.is_empty() && routes.is_empty() && runtimes.is_empty() {
        diagnostics.push(Diagnostic {
            id: "empty-environment".to_string(),
            severity: DiagnosticSeverity::Ok,
            title: "Nothing to check yet".to_string(),
            detail: "Add a site or install a runtime, then run the doctor again.".to_string(),
        });
    }

    Ok(diagnostics)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn http_client_sends_request_and_reads_response() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("server addr");
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept request");
            let mut buffer = [0_u8; 1024];
            let _ = socket.read(&mut buffer).await;
            socket
                .write_all(
                    b"HTTP/1.1 201 Created\r\nContent-Length: 7\r\nX-Test: yes\r\n\r\ncreated",
                )
                .await
                .expect("write response");
        });

        let response = send_http_request(HttpRequestInput {
            method: "POST".to_string(),
            url: format!("http://{addr}/items"),
            headers: vec![HttpHeader {
                name: "Content-Type".to_string(),
                value: "application/json".to_string(),
            }],
            body: Some("{}".to_string()),
        })
        .await
        .expect("send request");

        assert_eq!(response.status, 201);
        assert_eq!(response.body, "created");
        assert!(response
            .headers
            .iter()
            .any(|header| header.name == "x-test" && header.value == "yes"));
    }

    #[tokio::test]
    async fn http_client_stops_reading_at_one_megabyte() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("server addr");
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept request");
            let mut buffer = [0_u8; 1024];
            let _ = socket.read(&mut buffer).await;
            let body = "a".repeat(MAX_HTTP_BODY_BYTES + 4096);
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(body.as_bytes()).await;
        });

        let response = send_http_request(HttpRequestInput {
            method: "GET".to_string(),
            url: format!("http://{addr}/big"),
            headers: Vec::new(),
            body: None,
        })
        .await
        .expect("send request");

        assert_eq!(
            response.body.len(),
            MAX_HTTP_BODY_BYTES + HTTP_TRUNCATION_NOTICE.len()
        );
        assert!(response.body.ends_with("response truncated at 1 MB"));
    }

    #[tokio::test]
    async fn http_client_rejects_non_http_urls() {
        let error = send_http_request(HttpRequestInput {
            method: "GET".to_string(),
            url: "file:///etc/passwd".to_string(),
            headers: Vec::new(),
            body: None,
        })
        .await
        .expect_err("non-http URL must be rejected");
        assert_eq!(error.code, "INVALID_URL");
    }
}

/// Write the current environment to `<directory>/devpanel.json` and return the file path.
#[tauri::command]
#[specta::specta]
pub async fn export_profile(
    state: State<'_, AppState>,
    directory: String,
) -> Result<String, IpcError> {
    let dir = std::path::PathBuf::from(directory);
    if !dir.is_dir() {
        return Err(IpcError::new(
            "INVALID_DIRECTORY",
            format!("{} is not a directory", dir.display()),
        ));
    }

    let db = state.db.clone();
    let profile = tokio::task::spawn_blocking(move || -> Result<EnvironmentProfile, CoreError> {
        Ok(EnvironmentProfile::from_state(
            db.get_settings()?,
            &db.list_sites()?,
            &db.list_proxy_routes()?,
            &db.list_runtimes()?,
        ))
    })
    .await
    .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
    .map_err(IpcError::from)?;

    let path = dir.join(PROFILE_FILE_NAME);
    tokio::fs::write(&path, profile.to_json().map_err(IpcError::from)?)
        .await
        .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
    Ok(path.to_string_lossy().to_string())
}

/// Import an environment profile from a `devpanel.json` file.
#[tauri::command]
#[specta::specta]
pub async fn import_profile(
    state: State<'_, AppState>,
    path: String,
) -> Result<ProfileImportSummary, IpcError> {
    let path = std::path::PathBuf::from(path);
    let metadata = tokio::fs::metadata(&path)
        .await
        .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
    if metadata.len() > 1_048_576 {
        return Err(IpcError::new(
            "PROFILE_TOO_LARGE",
            "profile files are limited to 1 MB".to_string(),
        ));
    }

    let raw = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
    let profile = EnvironmentProfile::from_json(&raw).map_err(IpcError::from)?;

    let db = state.db.clone();
    let summary = tokio::task::spawn_blocking(move || db.apply_profile(&profile))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    crate::services::sync_caddy_config(state.inner()).await;
    Ok(summary)
}

/// Clone a Git repository into OpenDEV's projects folder and register it as a site.
#[tauri::command]
#[specta::specta]
pub async fn clone_site_repo(
    state: State<'_, AppState>,
    url: String,
    name: String,
) -> Result<SiteRecord, IpcError> {
    let url = validate_git_url(&url).map_err(IpcError::from)?;
    let slug = slugify(&name);
    if slug.is_empty() {
        return Err(IpcError::new(
            "INVALID_NAME",
            "use a project name with letters or digits".to_string(),
        ));
    }

    let projects_dir = state.paths.projects_dir();
    let target = projects_dir.join(&slug);
    if target.exists() {
        return Err(IpcError::new(
            "TARGET_EXISTS",
            format!("{} already exists", target.display()),
        ));
    }

    // Fail before cloning when the domain is already claimed by a site or proxy route.
    let domain = format!("{slug}.test");
    let db = state.db.clone();
    let domain_check = domain.clone();
    tokio::task::spawn_blocking(move || -> Result<(), CoreError> {
        let taken = db
            .list_sites()?
            .iter()
            .any(|site| site.domain == domain_check)
            || db
                .list_proxy_routes()?
                .iter()
                .any(|route| route.domain == domain_check);
        if taken {
            return Err(CoreError::Validation(format!(
                "{domain_check} is already registered"
            )));
        }
        Ok(())
    })
    .await
    .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
    .map_err(IpcError::from)?;

    tokio::fs::create_dir_all(&projects_dir)
        .await
        .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;

    let mut command = tokio::process::Command::new("git");
    command
        .args(["clone", "--depth", "1", "--", &url])
        .arg(&target)
        .env("GIT_TERMINAL_PROMPT", "0")
        .kill_on_drop(true);

    let output =
        match tokio::time::timeout(std::time::Duration::from_secs(120), command.output()).await {
            Ok(Ok(output)) => output,
            Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(IpcError::new(
                    "GIT_MISSING",
                    "git is not installed or not on PATH".to_string(),
                ))
            }
            Ok(Err(error)) => return Err(IpcError::new("GIT_FAILED", error.to_string())),
            Err(_) => {
                let _ = tokio::fs::remove_dir_all(&target).await;
                return Err(IpcError::new(
                    "GIT_TIMEOUT",
                    "git clone timed out after 120 seconds".to_string(),
                ));
            }
        };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let _ = tokio::fs::remove_dir_all(&target).await;
        return Err(IpcError::new(
            "GIT_CLONE_FAILED",
            if stderr.is_empty() {
                "git clone failed".to_string()
            } else {
                stderr
            },
        ));
    }

    let input = CreateSiteInput {
        name: name.trim().to_string(),
        domain,
        path: target.to_string_lossy().to_string(),
        document_root: detect_document_root(&target),
        php_version: None,
        node_version: None,
        https_enabled: true,
    };
    let db = state.db.clone();
    let created = tokio::task::spawn_blocking(move || db.create_site(input)).await;
    let site = match created {
        Ok(Ok(site)) => site,
        Ok(Err(error)) => {
            // The folder was cloned by this call and could not be registered.
            let _ = tokio::fs::remove_dir_all(&target).await;
            return Err(IpcError::from(error));
        }
        Err(error) => {
            let _ = tokio::fs::remove_dir_all(&target).await;
            return Err(IpcError::new("TASK_JOIN_ERROR", error.to_string()));
        }
    };
    crate::services::sync_caddy_config(state.inner()).await;
    Ok(site)
}

/// Resolve a site's `.env` path, refusing directories and symlinks that escape the site.
async fn site_env_path(
    state: &AppState,
    site_id: &str,
) -> Result<(std::path::PathBuf, std::path::PathBuf), IpcError> {
    let db = state.db.clone();
    let id = site_id.to_string();
    let site = tokio::task::spawn_blocking(move || db.get_site(&id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;

    let site_dir = std::path::PathBuf::from(&site.path);
    let path = site_dir.join(".env");
    match tokio::fs::symlink_metadata(&path).await {
        Ok(meta) if meta.is_symlink() => Err(IpcError::new(
            "ENV_SYMLINK",
            "the site's .env is a symlink; edit its target directly".to_string(),
        )),
        Ok(meta) if meta.is_dir() => Err(IpcError::new(
            "ENV_IS_DIRECTORY",
            format!("{} is a directory", path.display()),
        )),
        Ok(meta) if meta.len() > 262_144 => Err(IpcError::new(
            "ENV_TOO_LARGE",
            ".env files are limited to 256 KB".to_string(),
        )),
        Ok(_) => Ok((path, site_dir)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok((path, site_dir)),
        Err(error) => Err(IpcError::new("IO_ERROR", error.to_string())),
    }
}

/// Read a site's `.env` file, keeping variables in file order.
#[tauri::command]
#[specta::specta]
pub async fn read_site_env(
    state: State<'_, AppState>,
    site_id: String,
) -> Result<SiteEnvFile, IpcError> {
    let (path, _) = site_env_path(&state, &site_id).await?;
    let exists = tokio::fs::try_exists(&path)
        .await
        .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
    let raw = if exists {
        tokio::fs::read_to_string(&path)
            .await
            .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?
    } else {
        String::new()
    };

    Ok(SiteEnvFile {
        path: path.to_string_lossy().to_string(),
        exists,
        variables: EnvFile::parse(&raw)
            .pairs()
            .into_iter()
            .map(|(key, value)| EnvVariable {
                key: key.to_string(),
                value: value.to_string(),
            })
            .collect(),
    })
}

/// Replace a site's `.env` variables, preserving comments and untouched lines.
#[tauri::command]
#[specta::specta]
pub async fn save_site_env(
    state: State<'_, AppState>,
    site_id: String,
    variables: Vec<EnvVariable>,
) -> Result<SiteEnvFile, IpcError> {
    let mut normalized: Vec<(String, String)> = Vec::with_capacity(variables.len());
    for variable in variables {
        let key = variable.key.trim().to_string();
        if !is_valid_env_key(&key) {
            return Err(IpcError::new(
                "INVALID_ENV_KEY",
                format!("'{}' is not a valid variable name", variable.key),
            ));
        }
        if !is_valid_env_value(&variable.value) {
            return Err(IpcError::new(
                "INVALID_ENV_VALUE",
                format!("'{}' must be single-line and under 8 KB", key),
            ));
        }
        if normalized.iter().any(|(existing, _)| existing == &key) {
            return Err(IpcError::new(
                "DUPLICATE_ENV_KEY",
                format!("'{key}' is listed more than once"),
            ));
        }
        normalized.push((key, variable.value));
    }

    let (path, site_dir) = site_env_path(&state, &site_id).await?;
    if !tokio::fs::metadata(&site_dir)
        .await
        .map(|m| m.is_dir())
        .unwrap_or(false)
    {
        return Err(IpcError::new(
            "SITE_PATH_MISSING",
            format!("{} is not a directory", site_dir.display()),
        ));
    }

    let existing = match tokio::fs::read_to_string(&path).await {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(IpcError::new("IO_ERROR", error.to_string())),
    };
    let rendered = merge_env_file(&existing, &normalized);

    // Write to a unique sibling temp file first so a failed write cannot truncate the original.
    let path_for_write = path.clone();
    tokio::task::spawn_blocking(move || write_env_file(&path_for_write, &rendered))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;

    Ok(SiteEnvFile {
        path: path.to_string_lossy().to_string(),
        exists: true,
        variables: normalized
            .into_iter()
            .map(|(key, value)| EnvVariable { key, value })
            .collect(),
    })
}

/// Start the local webhook capture listener on `127.0.0.1:<port>`.
#[tauri::command]
#[specta::specta]
pub async fn start_webhook_listener(
    state: State<'_, AppState>,
    port: u16,
) -> Result<WebhookStatus, IpcError> {
    state
        .webhook
        .start(state.db.clone(), port)
        .await
        .map_err(|message| IpcError::new("WEBHOOK_BIND_FAILED", message))
}

/// Stop the webhook capture listener.
#[tauri::command]
#[specta::specta]
pub async fn stop_webhook_listener(state: State<'_, AppState>) -> Result<WebhookStatus, IpcError> {
    Ok(state.webhook.stop().await)
}

/// Report whether the webhook listener is running.
#[tauri::command]
#[specta::specta]
pub async fn get_webhook_status(state: State<'_, AppState>) -> Result<WebhookStatus, IpcError> {
    Ok(state.webhook.status().await)
}

/// List captured webhook requests, newest first (maximum 200 stored).
#[tauri::command]
#[specta::specta]
pub async fn list_webhook_requests(
    state: State<'_, AppState>,
    limit: u32,
) -> Result<Vec<WebhookRequest>, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_webhook_requests(limit))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Delete one captured request.
#[tauri::command]
#[specta::specta]
pub async fn delete_webhook_request(
    state: State<'_, AppState>,
    id: String,
) -> Result<(), IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.delete_webhook_request(&id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Delete every captured request.
#[tauri::command]
#[specta::specta]
pub async fn clear_webhook_requests(state: State<'_, AppState>) -> Result<(), IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.clear_webhook_requests())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Zip a site's folder into `<data>/backups/snapshots` and record it.
#[tauri::command]
#[specta::specta]
pub async fn create_site_snapshot(
    state: State<'_, AppState>,
    site_id: String,
) -> Result<SiteSnapshot, IpcError> {
    let db = state.db.clone();
    let id = site_id.clone();
    let site = tokio::task::spawn_blocking(move || db.get_site(&id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;

    let snapshots_dir = state.paths.backups_dir().join("snapshots");
    tokio::fs::create_dir_all(&snapshots_dir)
        .await
        .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;

    let slug = {
        let slug = slugify(&site.name);
        if slug.is_empty() {
            "site".to_string()
        } else {
            slug
        }
    };
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let mut zip_path = snapshots_dir.join(format!("{slug}-{stamp}.zip"));
    if zip_path.exists() {
        let id = new_snapshot_id();
        let short = &id[..8];
        zip_path = snapshots_dir.join(format!("{slug}-{stamp}-{short}.zip"));
    }

    let site_dir = std::path::PathBuf::from(&site.path);
    let zip_for_task = zip_path.clone();
    let summary = tokio::task::spawn_blocking(move || create_site_zip(&site_dir, &zip_for_task))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;

    let snapshot = SiteSnapshot {
        id: new_snapshot_id(),
        site_id,
        site_name: site.name,
        site_path: site.path,
        path: zip_path.to_string_lossy().to_string(),
        files: summary.files,
        size_bytes: summary.bytes,
        created_at: chrono::Utc::now().to_rfc3339(),
    };
    let record = snapshot.clone();
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.save_site_snapshot(&record))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    Ok(snapshot)
}

/// List saved site snapshots, newest first.
#[tauri::command]
#[specta::specta]
pub async fn list_site_snapshots(
    state: State<'_, AppState>,
) -> Result<Vec<SiteSnapshot>, IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.list_site_snapshots())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Delete a snapshot row and its zip file.
#[tauri::command]
#[specta::specta]
pub async fn delete_site_snapshot(state: State<'_, AppState>, id: String) -> Result<(), IpcError> {
    let db = state.db.clone();
    let lookup = id.clone();
    let snapshot = tokio::task::spawn_blocking(move || db.find_site_snapshot(&lookup))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    match tokio::fs::remove_file(&snapshot.path).await {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(IpcError::new("IO_ERROR", error.to_string())),
    }
    let record = id.clone();
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.delete_site_snapshot(&record))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    Ok(())
}

/// Extract a snapshot into its site's folder, overwriting changed files.
#[tauri::command]
#[specta::specta]
pub async fn restore_site_snapshot(
    state: State<'_, AppState>,
    id: String,
) -> Result<SnapshotSummary, IpcError> {
    let db = state.db.clone();
    let lookup = id.clone();
    let snapshot = tokio::task::spawn_blocking(move || db.find_site_snapshot(&lookup))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    let site_dir = if !snapshot.site_path.trim().is_empty() {
        std::path::PathBuf::from(&snapshot.site_path)
    } else {
        // Older snapshots did not store the project path; fall back to the registered site.
        let site_db = state.db.clone();
        let site_id = snapshot.site_id.clone();
        let site = tokio::task::spawn_blocking(move || site_db.get_site(&site_id))
            .await
            .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
            .map_err(IpcError::from)?;
        std::path::PathBuf::from(&site.path)
    };

    let zip_path = std::path::PathBuf::from(&snapshot.path);
    if !zip_path.is_file() {
        return Err(IpcError::new(
            "SNAPSHOT_MISSING",
            format!("{} no longer exists", zip_path.display()),
        ));
    }
    tokio::task::spawn_blocking(move || restore_site_zip(&zip_path, &site_dir))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Detect supported ORMs in registered sites.
#[tauri::command]
#[specta::specta]
pub async fn list_site_orms(
    state: State<'_, AppState>,
) -> Result<Vec<devpanel_core::SiteOrm>, IpcError> {
    crate::orm::list_site_orms(state.inner()).await
}

/// Run an allow-listed action with a site's project-local ORM CLI.
#[tauri::command]
#[specta::specta]
pub async fn run_orm_action(
    state: State<'_, AppState>,
    site_id: String,
    kind: devpanel_core::OrmKind,
    action: String,
) -> Result<devpanel_core::OrmCommandOutput, IpcError> {
    crate::orm::run_orm_action(state.inner(), site_id, kind, action).await
}

/// List ORM CLIs installed in OpenDEV's managed global npm prefix.
#[tauri::command]
#[specta::specta]
pub async fn list_global_orms(
    state: State<'_, AppState>,
) -> Result<Vec<devpanel_core::GlobalOrmCli>, IpcError> {
    crate::orm::list_global_orms(state.inner()).await
}

/// Install the latest version of an allow-listed ORM CLI globally under OpenDEV.
#[tauri::command]
#[specta::specta]
pub async fn install_global_orm(
    state: State<'_, AppState>,
    kind: devpanel_core::OrmKind,
) -> Result<devpanel_core::OrmCommandOutput, IpcError> {
    crate::orm::install_global_orm(state.inner(), kind).await
}

/// Uninstall an ORM CLI from OpenDEV's managed global npm prefix.
#[tauri::command]
#[specta::specta]
pub async fn uninstall_global_orm(
    state: State<'_, AppState>,
    kind: devpanel_core::OrmKind,
) -> Result<devpanel_core::OrmCommandOutput, IpcError> {
    crate::orm::uninstall_global_orm(state.inner(), kind).await
}
