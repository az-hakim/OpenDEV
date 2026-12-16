use std::sync::{Arc, Mutex};

use devpanel_core::{AppDatabase, AppPaths, OsKind, SystemHealth};
use devpanel_services::Supervisor;
use sysinfo::{Disks, System};

use crate::webhook::WebhookReceiver;

/// Shared application state managed by Tauri.
pub struct AppState {
    /// Resolved OS-native paths.
    pub paths: AppPaths,
    /// SQLite database handle.
    pub db: AppDatabase,
    /// Process supervisor for managed services.
    pub supervisor: Arc<Supervisor>,
    /// Detected operating system.
    pub os: OsKind,
    /// Cached `sysinfo::System` for fast CPU/memory polling.
    pub sys: Arc<Mutex<System>>,
    /// Local webhook capture listener.
    pub webhook: WebhookReceiver,
}

impl AppState {
    /// Initialize application directories, SQLite database, platform bundle, and supervisor.
    pub fn initialize() -> anyhow::Result<Self> {
        let paths = AppPaths::resolve()?;
        paths.ensure_dirs()?;
        let db = AppDatabase::open(&paths.db_path())?;
        db.reconcile_services_on_startup()?;
        let platform = devpanel_platform::current_platform();
        let supervisor = Arc::new(Supervisor::new(db.clone(), platform.process_group));

        let mut sys = System::new_all();
        sys.refresh_all();

        Ok(Self {
            paths,
            db,
            supervisor,
            os: platform.os,
            sys: Arc::new(Mutex::new(sys)),
            webhook: WebhookReceiver::new(),
        })
    }
}

/// Collect a [`SystemHealth`] snapshot without borrowing the full [`AppState`].
pub fn collect_health_snapshot(db: &AppDatabase, os: OsKind, sys: &Mutex<System>) -> SystemHealth {
    let services = db.list_services().unwrap_or_default();
    let mut running = 0_u32;
    let mut stopped = 0_u32;
    let mut not_installed = 0_u32;
    for svc in &services {
        match svc.status {
            devpanel_core::ServiceStatus::Running | devpanel_core::ServiceStatus::Starting => {
                running += 1;
            }
            devpanel_core::ServiceStatus::Stopped
            | devpanel_core::ServiceStatus::Stopping
            | devpanel_core::ServiceStatus::Error => {
                stopped += 1;
            }
            devpanel_core::ServiceStatus::NotInstalled => {
                not_installed += 1;
            }
        }
    }

    let (cpu_usage_percent, memory_used_mb, memory_total_mb) = {
        if let Ok(mut guard) = sys.lock() {
            guard.refresh_cpu_usage();
            guard.refresh_memory();
            let cpu = guard.global_cpu_usage();
            let mem_used = guard.used_memory() / (1024 * 1024);
            let mem_total = guard.total_memory() / (1024 * 1024);
            (cpu, mem_used, mem_total)
        } else {
            (0.0, 0, 0)
        }
    };

    let disks = Disks::new_with_refreshed_list();
    let (disk_used_gb, disk_total_gb) = disks
        .list()
        .first()
        .map(|d| {
            let total = d.total_space() / (1024 * 1024 * 1024);
            let avail = d.available_space() / (1024 * 1024 * 1024);
            (total.saturating_sub(avail), total)
        })
        .unwrap_or((0, 0));

    let uptime_secs = System::uptime();
    let mem_ratio = if memory_total_mb > 0 {
        (memory_used_mb as f32) / (memory_total_mb as f32)
    } else {
        0.0
    };
    let penalty = ((cpu_usage_percent * 0.3) + (mem_ratio * 30.0)).round() as u8;
    let health_score = 100_u8.saturating_sub(penalty).max(25);

    SystemHealth {
        cpu_usage_percent,
        memory_used_mb,
        memory_total_mb,
        disk_used_gb,
        disk_total_gb,
        uptime_secs,
        health_score,
        running_services: running,
        stopped_services: stopped,
        not_installed_services: not_installed,
        os_name: System::long_os_version().unwrap_or_else(|| format!("{os:?}")),
        arch: std::env::consts::ARCH.to_string(),
    }
}
