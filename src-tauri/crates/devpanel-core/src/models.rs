use serde::{Deserialize, Serialize};
use specta::Type;

/// Current schema version of the portable `devpanel.json` environment profile.
pub const DEFAULT_PROFILE_SCHEMA: u32 = 1;

/// Supported operating systems.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OsKind {
    /// Microsoft Windows 10/11.
    Windows,
    /// Apple macOS.
    MacOs,
    /// Linux (Fedora, Ubuntu, etc.).
    Linux,
}

impl OsKind {
    /// Stable lowercase identifier matching the manifest and SQLite encoding.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "macos",
            Self::Linux => "linux",
        }
    }
}

/// Managed service category.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ServiceKind {
    /// Caddy reverse proxy.
    Caddy,
    /// MariaDB / MySQL database server.
    MariaDb,
    /// PostgreSQL database server.
    Postgres,
    /// Redis / Valkey in-memory store.
    Redis,
    /// Local SMTP mail catcher.
    Mailpit,
    /// Local `.test` DNS server.
    Dns,
    /// Custom or test supervised process.
    Custom,
}

/// Lifecycle state of a managed service.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    /// Installed and not running.
    Stopped,
    /// Spawned and awaiting health check.
    Starting,
    /// Running and healthy.
    Running,
    /// Shutting down gracefully.
    Stopping,
    /// Exited unexpectedly or failed health check.
    Error,
    /// Binary not yet installed via App Store.
    NotInstalled,
}

/// Supervisor restart policy when a child process exits unexpectedly.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RestartPolicy {
    /// Never restart automatically.
    Never,
    /// Restart only if the exit code is non-zero.
    OnFailure,
    /// Always restart unless explicitly stopped by the user.
    Always,
}

/// Persisted and live state of a managed service.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct ServiceRecord {
    /// Unique identifier (e.g. `caddy`, `mariadb`).
    pub id: String,
    /// Human-readable display name.
    pub name: String,
    /// Service category.
    pub kind: ServiceKind,
    /// Current runtime status.
    pub status: ServiceStatus,
    /// Localhost port the service binds to (`127.0.0.1:<port>`).
    pub port: u16,
    /// Installed version string, if known.
    pub version: Option<String>,
    /// Whether to start automatically when OpenDEV boots.
    pub auto_start: bool,
    /// Restart behavior if the process exits unexpectedly.
    pub restart_policy: RestartPolicy,
    /// Active OS process ID when running.
    pub pid: Option<u32>,
    /// Path to the service log file.
    pub log_path: Option<String>,
}

/// A local project site served by OpenDEV.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct SiteRecord {
    /// Unique identifier (UUID).
    pub id: String,
    /// Short project name.
    pub name: String,
    /// Local domain (e.g. `myapp.test`).
    pub domain: String,
    /// Absolute path to the project directory.
    pub path: String,
    /// Relative or absolute document root (e.g. `public`).
    pub document_root: String,
    /// Selected PHP version override, if any.
    pub php_version: Option<String>,
    /// Selected Node.js version override, if any.
    pub node_version: Option<String>,
    /// Whether local HTTPS is enabled for this site.
    pub https_enabled: bool,
    /// Whether Xdebug is enabled for this site.
    pub xdebug_enabled: bool,
    /// ISO-8601 creation timestamp.
    pub created_at: String,
}

/// Request payload for registering a new site.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct CreateSiteInput {
    /// Short project name.
    pub name: String,
    /// Local domain (defaults to `<slug>.test` if omitted/empty).
    pub domain: String,
    /// Absolute path to project folder.
    pub path: String,
    /// Document root relative to project folder (e.g. `public` or `.`).
    pub document_root: String,
    /// Optional PHP version.
    pub php_version: Option<String>,
    /// Optional Node.js version.
    pub node_version: Option<String>,
    /// Enable HTTPS via local CA.
    pub https_enabled: bool,
}

/// Installable runtime or tool category.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeKind {
    /// PHP interpreter / FPM.
    Php,
    /// Node.js runtime.
    Node,
    /// Caddy web server.
    Caddy,
    /// MariaDB database server.
    MariaDb,
    /// PostgreSQL database server.
    Postgres,
    /// Redis / Valkey server.
    Redis,
    /// Mailpit SMTP catcher.
    Mailpit,
    /// Cloudflare tunnel binary.
    Cloudflared,
    /// Composer PHP package manager.
    Composer,
    /// pnpm package manager.
    Pnpm,
    /// Bun JavaScript runtime and package manager.
    Bun,
    /// Yarn package manager.
    Yarn,
    /// Deno runtime and package manager.
    Deno,
}

impl RuntimeKind {
    /// Stable lowercase identifier matching the manifest and SQLite encoding.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Php => "php",
            Self::Node => "node",
            Self::Caddy => "caddy",
            Self::MariaDb => "mariadb",
            Self::Postgres => "postgres",
            Self::Redis => "redis",
            Self::Mailpit => "mailpit",
            Self::Cloudflared => "cloudflared",
            Self::Composer => "composer",
            Self::Pnpm => "pnpm",
            Self::Bun => "bun",
            Self::Yarn => "yarn",
            Self::Deno => "deno",
        }
    }
}

/// Record of an installed runtime/tool stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct InstalledRuntime {
    /// Unique identifier.
    pub id: String,
    /// Runtime category.
    pub kind: RuntimeKind,
    /// Semantic version string.
    pub version: String,
    /// Installation directory inside OpenDEV's runtimes folder.
    pub install_path: String,
    /// Verified SHA-256 checksum.
    pub sha256: String,
    /// Whether this version is the active global default for its kind.
    pub is_default: bool,
    /// ISO-8601 install timestamp.
    pub installed_at: String,
}

/// Application theme preference.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    /// Dark theme.
    Dark,
    /// Light theme.
    Light,
    /// Follow OS appearance.
    System,
}

/// Persisted global application settings.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct AppSettings {
    /// UI color theme.
    pub theme: ThemePreference,
    /// Default local TLD for sites (default: `test`).
    pub default_tld: String,
    /// Restore stopped conflicting services when OpenDEV exits.
    pub restore_conflicts_on_exit: bool,
    /// Launch OpenDEV automatically at OS login.
    pub launch_at_login: bool,
    /// Start services marked `auto_start` when OpenDEV opens.
    pub auto_start_services: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            default_tld: "test".to_string(),
            restore_conflicts_on_exit: true,
            launch_at_login: false,
            auto_start_services: true,
        }
    }
}

/// Rollback record storing prior OS state before a privileged or system-level change.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct RollbackEntry {
    /// Unique identifier.
    pub id: String,
    /// Action category (e.g. `hosts`, `dns`, `trust_store`, `service_stop`).
    pub action_kind: String,
    /// Affected target (e.g. systemd unit name, resolver file path).
    pub target: String,
    /// JSON-serialized prior state for clean restoration.
    pub before_state_json: String,
    /// ISO-8601 timestamp.
    pub created_at: String,
}

/// Live host telemetry and summary counts for the Overview dashboard.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq)]
pub struct SystemHealth {
    /// Global CPU utilization percentage (0.0 - 100.0).
    pub cpu_usage_percent: f32,
    /// Used RAM in MiB.
    pub memory_used_mb: u64,
    /// Total RAM in MiB.
    pub memory_total_mb: u64,
    /// Used disk space on primary volume in GiB.
    pub disk_used_gb: u64,
    /// Total disk space on primary volume in GiB.
    pub disk_total_gb: u64,
    /// Host uptime in seconds.
    pub uptime_secs: u64,
    /// Composite health score (0 - 100).
    pub health_score: u8,
    /// Count of services currently in `Running` state.
    pub running_services: u32,
    /// Count of installed services currently stopped.
    pub stopped_services: u32,
    /// Count of services not yet installed.
    pub not_installed_services: u32,
    /// Host operating system description.
    pub os_name: String,
    /// CPU architecture.
    pub arch: String,
}

/// Origin stream of a captured log line.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogStream {
    /// Child process standard output.
    Stdout,
    /// Child process standard error.
    Stderr,
    /// Supervisor lifecycle or health event.
    System,
}

/// Severity level of a log entry.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    /// Informational message.
    Info,
    /// Warning condition.
    Warn,
    /// Error condition.
    Error,
}

/// Structured log line emitted by the process supervisor or core services.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct LogEntry {
    /// ISO-8601 timestamp.
    pub timestamp: String,
    /// Service or site ID.
    pub service_id: String,
    /// Source stream.
    pub stream: LogStream,
    /// Parsed or assigned severity level.
    pub level: LogLevel,
    /// Raw log line text.
    pub message: String,
}

/// Diagnostic application info returned to the UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct AppInfo {
    /// Application name (`OpenDEV`).
    pub name: String,
    /// Application semantic version.
    pub version: String,
    /// Detected operating system.
    pub os: OsKind,
    /// Application local data directory path.
    pub data_dir: String,
    /// Application configuration directory path.
    pub config_dir: String,
    /// SQLite database file path.
    pub db_path: String,
}

/// A TCP socket currently listening on the host, as shown by the port monitor.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct ListeningPort {
    /// Local IP address the socket is bound to.
    pub address: String,
    /// Bound TCP port.
    pub port: u16,
    /// Owning process ID when the OS exposes it.
    pub pid: Option<u32>,
    /// Owning process name when the OS exposes it.
    pub process_name: Option<String>,
}

/// Local domain routed to an arbitrary HTTP upstream through Caddy.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct ProxyRoute {
    /// Unique identifier (UUID).
    pub id: String,
    /// Local domain (e.g. `api.test`).
    pub domain: String,
    /// Upstream origin (e.g. `http://127.0.0.1:3000`).
    pub upstream: String,
    /// ISO-8601 creation timestamp.
    pub created_at: String,
}

/// Single HTTP header sent by the built-in request client.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct HttpHeader {
    /// Header name.
    pub name: String,
    /// Header value.
    pub value: String,
}

/// Request payload for the built-in HTTP request client.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct HttpRequestInput {
    /// HTTP method (GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS).
    pub method: String,
    /// Absolute `http://` or `https://` URL.
    pub url: String,
    /// Request headers.
    pub headers: Vec<HttpHeader>,
    /// Optional request body.
    pub body: Option<String>,
}

/// Response returned by the built-in HTTP request client.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct HttpResponseOutput {
    /// HTTP status code.
    pub status: u16,
    /// Response headers.
    pub headers: Vec<HttpHeader>,
    /// Response body (truncated by the backend for very large payloads).
    pub body: String,
    /// Request duration in milliseconds.
    pub duration_ms: u64,
}

/// Severity of a config doctor finding.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DiagnosticSeverity {
    /// Everything checked out.
    Ok,
    /// Likely to cause problems but the app can still run.
    Warning,
    /// Broken configuration that will stop a site or service from working.
    Error,
}

/// Single result from the config doctor checks.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct Diagnostic {
    /// Stable identifier of the check.
    pub id: String,
    /// Finding severity.
    pub severity: DiagnosticSeverity,
    /// Short human-readable title.
    pub title: String,
    /// Explanation and suggested fix.
    pub detail: String,
}

/// One key/value pair from a site's `.env` file.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct EnvVariable {
    /// Variable name.
    pub key: String,
    /// Unquoted value.
    pub value: String,
}

/// A site's `.env` contents together with the file it was read from.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct SiteEnvFile {
    /// Absolute path of the `.env` file.
    pub path: String,
    /// Whether the file already exists on disk.
    pub exists: bool,
    /// Variables in file order.
    pub variables: Vec<EnvVariable>,
}

/// One captured webhook request.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct WebhookRequest {
    /// Unique capture id.
    pub id: String,
    /// HTTP method.
    pub method: String,
    /// Request path including query string.
    pub path: String,
    /// Request headers in arrival order.
    pub headers: Vec<HttpHeader>,
    /// Body decoded as UTF-8 with invalid bytes replaced.
    pub body: String,
    /// Body size in bytes as received.
    pub size: u64,
    /// ISO-8601 receive timestamp.
    pub received_at: String,
}

/// State of the local webhook listener.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct WebhookStatus {
    /// Whether the socket is bound.
    pub listening: bool,
    /// Bound port (`0` when stopped).
    pub port: u16,
    /// Full capture URL shown in the UI.
    pub url: String,
}

/// Metadata for a saved site folder snapshot.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct SiteSnapshot {
    /// Unique snapshot id.
    pub id: String,
    /// Site the snapshot belongs to.
    pub site_id: String,
    /// Site name at capture time.
    pub site_name: String,
    /// Project folder at capture time, so restoring works even if the site was deleted.
    pub site_path: String,
    /// Absolute path of the zip file.
    pub path: String,
    /// Number of files stored.
    pub files: u64,
    /// Uncompressed size in bytes.
    pub size_bytes: u64,
    /// ISO-8601 creation timestamp.
    pub created_at: String,
}
