use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

/// Emitted whenever a supervised service transitions status or updates PID.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct ServiceStatusChangedEvent {
    /// Service identifier.
    pub service_id: String,
    /// Updated lifecycle status.
    pub status: devpanel_core::ServiceStatus,
    /// Active PID if running.
    pub pid: Option<u32>,
}

/// Emitted for real-time log tailing in the Logs page.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct ProcessLogEvent {
    /// Structured log entry.
    pub entry: devpanel_core::LogEntry,
}

/// Emitted periodically with refreshed host telemetry for the Overview dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct SystemMetricsEvent {
    /// Current host telemetry snapshot.
    pub health: devpanel_core::SystemHealth,
}

/// Emitted while a runtime artifact is downloading from the App Store.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct RuntimeInstallProgressEvent {
    /// Artifact identifier.
    pub artifact_id: String,
    /// Bytes downloaded so far.
    pub downloaded_bytes: u64,
    /// Total bytes expected (0 when the server does not report it).
    pub total_bytes: u64,
}
