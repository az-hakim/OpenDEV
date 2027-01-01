//! Start installed runtimes as supervised services and keep the Caddy config in sync.

use std::path::{Path, PathBuf};
use std::time::Duration;

use devpanel_core::{CoreError, IpcError, RuntimeKind, ServiceKind, ServiceRecord, ServiceStatus};
use devpanel_net::generate_caddyfile;
use devpanel_runtimes::binary_path;
use devpanel_services::ProcessSpec;
use tauri::{AppHandle, Manager};
use tauri_specta::Event;

use crate::events::ServiceStatusChangedEvent;
use crate::state::AppState;

/// Caddy HTTP port for managed sites (matches the seeded service port).
pub const CADDY_HTTP_PORT: u16 = 8080;
/// Caddy HTTPS port for managed sites.
pub const CADDY_HTTPS_PORT: u16 = 8443;

/// Runtime kind that provides the binary for a service kind, if any.
#[must_use]
pub fn runtime_kind_for(kind: ServiceKind) -> Option<RuntimeKind> {
    match kind {
        ServiceKind::Caddy => Some(RuntimeKind::Caddy),
        ServiceKind::MariaDb => Some(RuntimeKind::MariaDb),
        ServiceKind::Postgres => Some(RuntimeKind::Postgres),
        ServiceKind::Redis => Some(RuntimeKind::Redis),
        ServiceKind::Mailpit => Some(RuntimeKind::Mailpit),
        ServiceKind::Dns | ServiceKind::Custom => None,
    }
}

/// Seeded service id that corresponds to a runtime kind.
#[must_use]
pub fn service_id_for_runtime(kind: RuntimeKind) -> Option<&'static str> {
    match kind {
        RuntimeKind::Caddy => Some("caddy"),
        RuntimeKind::MariaDb => Some("mariadb"),
        RuntimeKind::Postgres => Some("postgres"),
        RuntimeKind::Redis => Some("redis"),
        RuntimeKind::Mailpit => Some("mailpit"),
        RuntimeKind::Php
        | RuntimeKind::Node
        | RuntimeKind::Cloudflared
        | RuntimeKind::Composer
        | RuntimeKind::Pnpm
        | RuntimeKind::Bun
        | RuntimeKind::Yarn
        | RuntimeKind::Deno => None,
    }
}

/// Environment that keeps Caddy's local CA, certificates, and storage inside OpenDEV's data dir.
#[must_use]
pub fn caddy_env(data_dir: &Path) -> Vec<(String, String)> {
    let root = data_dir.join("caddy");
    let vars = [
        ("HOME", root.clone()),
        ("USERPROFILE", root.clone()),
        ("XDG_DATA_HOME", root.join("data")),
        ("XDG_CONFIG_HOME", root.join("config")),
        ("APPDATA", root.join("appdata")),
        ("LOCALAPPDATA", root.join("localappdata")),
    ];
    vars.into_iter()
        .map(|(key, value)| (key.to_string(), value.to_string_lossy().to_string()))
        .collect()
}

/// Arguments for running Caddy from a Caddyfile.
#[must_use]
pub fn caddy_run_args(config_path: &Path) -> Vec<String> {
    vec![
        "run".to_string(),
        "--config".to_string(),
        config_path.to_string_lossy().to_string(),
        "--adapter".to_string(),
        "caddyfile".to_string(),
    ]
}

/// Arguments for reloading a running Caddy from a Caddyfile.
#[must_use]
pub fn caddy_reload_args(config_path: &Path) -> Vec<String> {
    vec![
        "reload".to_string(),
        "--config".to_string(),
        config_path.to_string_lossy().to_string(),
        "--adapter".to_string(),
        "caddyfile".to_string(),
    ]
}

fn caddy_config_path(state: &AppState) -> PathBuf {
    state.paths.config_dir().join("Caddyfile")
}

/// Find the installed binary for `kind`, preferring the default version.
pub(crate) async fn resolve_runtime_binary(
    state: &AppState,
    kind: RuntimeKind,
) -> Result<(PathBuf, String), IpcError> {
    let db = state.db.clone();
    let mut matching: Vec<_> = tokio::task::spawn_blocking(move || db.list_runtimes())
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?
        .into_iter()
        .filter(|runtime| runtime.kind == kind)
        .collect();
    matching.sort_by_key(|runtime| !runtime.is_default);
    let runtime = matching.into_iter().next().ok_or_else(|| {
        IpcError::new(
            "RUNTIME_NOT_INSTALLED",
            format!("install {} from the App Store first", kind.as_str()),
        )
    })?;
    let program = binary_path(kind, Path::new(&runtime.install_path));
    if !program.is_file() {
        return Err(IpcError::new(
            "RUNTIME_BINARY_MISSING",
            format!(
                "{} is missing; reinstall {} from the App Store",
                program.display(),
                kind.as_str()
            ),
        ));
    }
    Ok((program, runtime.version))
}

/// Regenerate the Caddyfile from current sites and proxy routes.
///
/// Reloads a running Caddy when one is supervised; failures to reload are logged and
/// never block saving the site or route.
pub async fn sync_caddy_config(state: &AppState) {
    let db = state.db.clone();
    let generated = tokio::task::spawn_blocking(move || -> Result<String, CoreError> {
        Ok(generate_caddyfile(
            &db.list_sites()?,
            &db.list_proxy_routes()?,
            CADDY_HTTP_PORT,
            CADDY_HTTPS_PORT,
        ))
    })
    .await;
    let Ok(Ok(contents)) = generated else {
        tracing::warn!("could not generate Caddyfile");
        return;
    };

    let config_path = caddy_config_path(state);
    if let Some(parent) = config_path.parent() {
        if let Err(error) = tokio::fs::create_dir_all(parent).await {
            tracing::warn!(%error, "could not create config directory");
            return;
        }
    }
    if let Err(error) = tokio::fs::write(&config_path, contents).await {
        tracing::warn!(%error, "could not write Caddyfile");
        return;
    }

    if !state.supervisor.is_running("caddy").await {
        return;
    }
    let Ok((program, _)) = resolve_runtime_binary(state, RuntimeKind::Caddy).await else {
        return;
    };
    let mut command = tokio::process::Command::new(program);
    command
        .args(caddy_reload_args(&config_path))
        .kill_on_drop(true);
    let result = tokio::time::timeout(Duration::from_secs(10), command.output()).await;
    match result {
        Ok(Ok(output)) if output.status.success() => {}
        Ok(Ok(output)) => tracing::warn!(
            stderr = %String::from_utf8_lossy(&output.stderr).trim(),
            "caddy reload failed"
        ),
        Ok(Err(error)) => tracing::warn!(%error, "could not run caddy reload"),
        Err(_) => tracing::warn!("caddy reload timed out"),
    }
}

/// Start the installed runtime for a managed service.
pub async fn start_service(
    app: &AppHandle,
    state: &AppState,
    service_id: &str,
) -> Result<u32, IpcError> {
    let db = state.db.clone();
    let id = service_id.to_string();
    let service = tokio::task::spawn_blocking(move || db.get_service(&id))
        .await
        .map_err(|e| IpcError::new("TASK_JOIN_ERROR", e.to_string()))?
        .map_err(IpcError::from)?;

    let Some(runtime_kind) = runtime_kind_for(service.kind) else {
        return Err(IpcError::new(
            "SERVICE_UNSUPPORTED",
            format!("{} cannot be started by OpenDEV", service.name),
        ));
    };
    let (program, version) = resolve_runtime_binary(state, runtime_kind).await?;

    let args = match service.kind {
        ServiceKind::Caddy => {
            sync_caddy_config(state).await;
            caddy_run_args(&caddy_config_path(state))
        }
        _ => {
            return Err(IpcError::new(
                "SERVICE_UNSUPPORTED",
                format!(
                    "starting {} is not implemented yet; only Caddy is wired to the supervisor",
                    service.name
                ),
            ));
        }
    };

    let log_file = state.paths.logs_dir().join(format!("{}.log", service.id));
    let env = if service.kind == ServiceKind::Caddy {
        let env = caddy_env(state.paths.data_dir());
        for (_, dir) in &env {
            tokio::fs::create_dir_all(dir).await.map_err(|error| {
                IpcError::new(
                    "IO_ERROR",
                    format!("could not create Caddy data dir {dir}: {error}"),
                )
            })?;
        }
        env
    } else {
        Vec::new()
    };
    let pid = state
        .supervisor
        .start_process(
            &service.id,
            ProcessSpec {
                program,
                args,
                working_dir: None,
                env,
                log_file,
                restart_policy: service.restart_policy,
            },
        )
        .await
        .map_err(|error| match error {
            devpanel_services::SupervisorError::AlreadyRunning(_) => {
                IpcError::new("SERVICE_ALREADY_RUNNING", error.to_string())
            }
            other => IpcError::new("SUPERVISOR_ERROR", other.to_string()),
        })?;

    let _ = ServiceStatusChangedEvent {
        service_id: service.id.clone(),
        status: ServiceStatus::Running,
        pid: Some(pid),
    }
    .emit(app);
    tracing::info!(service = %service.id, %version, pid, "started service");
    Ok(pid)
}

/// Start every installed, `auto_start` service when the setting allows it.
pub async fn auto_start_services(app: &AppHandle, state: &AppState) {
    let db = state.db.clone();
    let candidates =
        tokio::task::spawn_blocking(move || -> Result<Vec<ServiceRecord>, CoreError> {
            if !db.get_settings()?.auto_start_services {
                return Ok(Vec::new());
            }
            Ok(db
                .list_services()?
                .into_iter()
                .filter(|service| service.auto_start && service.status == ServiceStatus::Stopped)
                .collect())
        })
        .await;
    let Ok(Ok(candidates)) = candidates else {
        tracing::warn!("could not read auto-start services");
        return;
    };

    for service in candidates {
        if let Err(error) = start_service(app, state, &service.id).await {
            tracing::warn!(service = %service.id, code = %error.code, "auto-start skipped: {}", error.message);
        }
    }
}

/// App handle helper for setup callbacks that only get a `State`.
pub async fn auto_start_from_handle(handle: AppHandle) {
    let state = handle.state::<AppState>();
    auto_start_services(&handle, state.inner()).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_services_to_runtimes_both_ways() {
        assert_eq!(
            runtime_kind_for(ServiceKind::Caddy),
            Some(RuntimeKind::Caddy)
        );
        assert_eq!(runtime_kind_for(ServiceKind::Dns), None);
        assert_eq!(
            service_id_for_runtime(RuntimeKind::Postgres),
            Some("postgres")
        );
        assert_eq!(service_id_for_runtime(RuntimeKind::Node), None);
        assert_eq!(service_id_for_runtime(RuntimeKind::Yarn), None);
        assert_eq!(service_id_for_runtime(RuntimeKind::Deno), None);
    }

    #[test]
    fn caddy_environment_stays_under_app_data_dir() {
        let data = Path::new("/data/opendev");
        let env = caddy_env(data);
        assert_eq!(env.len(), 6);
        for (_, value) in &env {
            assert!(
                Path::new(value).starts_with(data.join("caddy")),
                "{value} escaped the app data dir"
            );
        }
    }

    #[test]
    fn builds_caddy_run_and_reload_arguments() {
        let path = Path::new("/data/config/Caddyfile");
        assert_eq!(
            caddy_run_args(path),
            vec![
                "run",
                "--config",
                "/data/config/Caddyfile",
                "--adapter",
                "caddyfile"
            ]
        );
        assert_eq!(
            caddy_reload_args(path),
            vec![
                "reload",
                "--config",
                "/data/config/Caddyfile",
                "--adapter",
                "caddyfile"
            ]
        );
    }
}
