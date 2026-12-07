use devpanel_core::{
    AppInfo, AppSettings, CoreError, CreateSiteInput, InstalledRuntime, IpcError, LogEntry, OsKind,
    RestartPolicy, ServiceRecord, ServiceStatus, SiteRecord, SystemHealth, ThemePreference,
};
use devpanel_db::{default_connection_info, DbConnectionInfo, DbEngine};
use devpanel_net::generate_caddyfile;
use devpanel_runtimes::{install_artifact, ManifestArtifact, RuntimeManifest};
use devpanel_services::ProcessSpec;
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

/// Start a dummy supervised process to exercise the process supervisor end-to-end.
#[tauri::command]
#[specta::specta]
pub async fn start_supervisor_probe(
    app: AppHandle,
    state: State<'_, AppState>,
    service_id: String,
) -> Result<u32, IpcError> {
    let (program, args) = if state.os == OsKind::Windows {
        (
            std::path::PathBuf::from("cmd"),
            vec![
                "/C".to_string(),
                format!("echo OpenDEV probe running for {service_id} && ping -n 30 127.0.0.1 >nul"),
            ],
        )
    } else {
        (
            std::path::PathBuf::from("sh"),
            vec![
                "-c".to_string(),
                format!("echo 'OpenDEV probe running for {service_id}'; sleep 30"),
            ],
        )
    };

    let log_file = state.paths.logs_dir().join(format!("{service_id}.log"));
    let pid = state
        .supervisor
        .start_process(
            &service_id,
            ProcessSpec {
                program,
                args,
                working_dir: None,
                env: Vec::new(),
                log_file,
                restart_policy: RestartPolicy::Never,
            },
        )
        .await
        .map_err(|e| IpcError::new("SUPERVISOR_ERROR", e.to_string()))?;

    let _ = ServiceStatusChangedEvent {
        service_id,
        status: ServiceStatus::Running,
        pid: Some(pid),
    }
    .emit(&app);

    Ok(pid)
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
    tokio::task::spawn_blocking(move || db.create_site(input))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Delete a local site by ID.
#[tauri::command]
#[specta::specta]
pub async fn delete_site(state: State<'_, AppState>, site_id: String) -> Result<(), IpcError> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || db.delete_site(&site_id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
}

/// Preview the generated Caddyfile configuration for all registered sites.
#[tauri::command]
#[specta::specta]
pub async fn preview_caddyfile(state: State<'_, AppState>) -> Result<String, IpcError> {
    let db = state.db.clone();
    let sites = tokio::task::spawn_blocking(move || db.list_sites())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;
    Ok(generate_caddyfile(&sites, 8080, 8443))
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
    let record = runtime;
    tokio::task::spawn_blocking(move || -> Result<InstalledRuntime, CoreError> {
        db.upsert_runtime(&record)?;
        let has_default = db
            .list_runtimes()?
            .iter()
            .any(|r| r.kind == record.kind && r.is_default);
        if !has_default {
            db.set_default_runtime(&record.id)?;
        }
        db.find_runtime(&record.id)
    })
    .await
    .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
    .map_err(IpcError::from)
}

/// Delete an installed runtime from disk and SQLite.
#[tauri::command]
#[specta::specta]
pub async fn uninstall_runtime(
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

    let install_path = std::path::PathBuf::from(&runtime.install_path);
    if install_path.exists() {
        tokio::fs::remove_dir_all(&install_path)
            .await
            .map_err(|e| IpcError::new("IO_ERROR", e.to_string()))?;
    }

    tokio::task::spawn_blocking(move || db.delete_runtime(&runtime_id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)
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
