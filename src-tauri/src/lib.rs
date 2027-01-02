//! OpenDEV Tauri 2 application shell, typed IPC registry, tray integration, and lifecycle hooks.

mod commands;
mod events;
mod orm;
mod services;
mod state;
mod tray;
mod webhook;

use std::sync::Arc;

use tauri::Manager;
use tauri_specta::{collect_commands, collect_events, Builder, Event};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use crate::events::{
    ProcessLogEvent, RuntimeInstallProgressEvent, ServiceStatusChangedEvent, SystemMetricsEvent,
};
use crate::state::{collect_health_snapshot, AppState};

fn build_specta() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::get_app_info,
            commands::get_system_health,
            commands::list_services,
            commands::set_service_auto_start,
            commands::start_service,
            commands::stop_supervised_service,
            commands::get_recent_logs,
            commands::list_sites,
            commands::create_site,
            commands::delete_site,
            commands::preview_caddyfile,
            commands::list_installed_runtimes,
            commands::list_database_connections,
            commands::get_settings,
            commands::save_settings,
            commands::set_theme,
            commands::get_available_runtimes,
            commands::install_runtime,
            commands::uninstall_runtime,
            commands::set_default_runtime,
            commands::list_listening_ports,
            commands::kill_port_process,
            commands::list_proxy_routes,
            commands::save_proxy_route,
            commands::delete_proxy_route,
            commands::send_http_request,
            commands::run_config_doctor,
            commands::export_profile,
            commands::import_profile,
            commands::clone_site_repo,
            commands::read_site_env,
            commands::save_site_env,
            commands::start_webhook_listener,
            commands::stop_webhook_listener,
            commands::get_webhook_status,
            commands::list_webhook_requests,
            commands::delete_webhook_request,
            commands::clear_webhook_requests,
            commands::create_site_snapshot,
            commands::list_site_snapshots,
            commands::delete_site_snapshot,
            commands::restore_site_snapshot,
            commands::list_site_orms,
            commands::run_orm_action,
            commands::list_global_orms,
            commands::install_global_orm,
            commands::uninstall_global_orm,
        ])
        .events(collect_events![
            ServiceStatusChangedEvent,
            ProcessLogEvent,
            SystemMetricsEvent,
            RuntimeInstallProgressEvent,
        ])
}

/// Boot the Tauri application.
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .init();

    let specta_builder = build_specta();

    let app_state = match AppState::initialize() {
        Ok(state) => state,
        Err(err) => {
            tracing::error!("failed to initialize OpenDEV state: {err:#}");
            std::process::exit(1);
        }
    };

    let supervisor_for_logs = Arc::clone(&app_state.supervisor);
    let supervisor_for_exit = Arc::clone(&app_state.supervisor);
    let db_for_metrics = app_state.db.clone();
    let sys_for_metrics = Arc::clone(&app_state.sys);
    let os_for_metrics = app_state.os;

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(app_state)
        .invoke_handler(specta_builder.invoke_handler())
        .setup(move |app| {
            specta_builder.mount_events(app);
            tray::setup_tray(app.handle())?;

            let handle_autostart = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                services::auto_start_from_handle(handle_autostart).await;
            });

            let handle_logs = app.handle().clone();
            let mut log_rx = supervisor_for_logs.subscribe_logs();
            tauri::async_runtime::spawn(async move {
                while let Ok(entry) = log_rx.recv().await {
                    let _ = ProcessLogEvent { entry }.emit(&handle_logs);
                }
            });

            let handle_metrics = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut ticker = tokio::time::interval(std::time::Duration::from_secs(3));
                loop {
                    ticker.tick().await;
                    let db = db_for_metrics.clone();
                    let sys = Arc::clone(&sys_for_metrics);
                    if let Ok(health) = tokio::task::spawn_blocking(move || {
                        collect_health_snapshot(&db, os_for_metrics, &sys)
                    })
                    .await
                    {
                        let _ = SystemMetricsEvent { health }.emit(&handle_metrics);
                    }
                }
            });

            Ok(())
        })
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(err) => {
            tracing::error!("failed to build Tauri application: {err:#}");
            std::process::exit(1);
        }
    };

    app.run(move |_app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            tauri::async_runtime::block_on(async {
                supervisor_for_exit.stop_all().await;
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use specta_typescript::{BigIntExportBehavior, Typescript};

    #[test]
    fn export_typescript_bindings() {
        let out_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("src")
            .join("bindings.ts");
        build_specta()
            .export(
                Typescript::default()
                    .header("// @ts-nocheck\n/* eslint-disable */")
                    .bigint(BigIntExportBehavior::Number),
                &out_path,
            )
            .expect("export TypeScript bindings");
        assert!(out_path.exists());
    }
}
