use std::path::Path;

use async_trait::async_trait;
use devpanel_core::OsKind;
use tokio::process::Command;

use crate::error::PlatformError;

/// Strict allow-list of privileged operations that OpenDEV's elevated helper may execute.
/// Arbitrary command strings are never permitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllowedElevatedOp {
    /// Install the local root CA certificate into the OS trust store.
    InstallRootCa { cert_path: String },
    /// Remove the local root CA certificate from the OS trust store.
    RemoveRootCa { cert_common_name: String },
    /// Configure OS DNS routing for the `.test` domain to `127.0.0.1:<port>`.
    ConfigureTestDns { port: u16 },
    /// Remove OS DNS routing for `.test`.
    RemoveTestDns,
    /// Allow binding ports 80/443 on Linux/macOS without running the GUI as root.
    AllowLowPorts { binary_path: String },
    /// Stop a conflicting system service (e.g. `httpd`, `mariadb`, `W3SVC`).
    StopSystemService { unit_name: String },
    /// Restore a previously stopped conflicting system service.
    StartSystemService { unit_name: String },
}

/// Manages fallback hosts-file blocks (`# >>> DevPanel >>>`).
#[async_trait]
pub trait HostsEditor: Send + Sync {
    /// Apply the set of local domains to the marked hosts block.
    async fn set_domains(&self, domains: &[String]) -> Result<(), PlatformError>;
    /// Remove the marked hosts block cleanly.
    async fn clear(&self) -> Result<(), PlatformError>;
}

/// Controls OS-managed background services (systemd, launchctl, Windows SCM) for Conflict Guard.
#[async_trait]
pub trait ServiceController: Send + Sync {
    /// Check whether a system service is currently active.
    async fn is_active(&self, service_name: &str) -> Result<bool, PlatformError>;
    /// Stop a system service.
    async fn stop(&self, service_name: &str) -> Result<(), PlatformError>;
    /// Start a system service.
    async fn start(&self, service_name: &str) -> Result<(), PlatformError>;
}

/// Installs and removes OpenDEV's local Root CA in the OS certificate trust store.
#[async_trait]
pub trait TrustStore: Send + Sync {
    /// Install a PEM/DER certificate into the OS root trust store.
    async fn install_ca(&self, cert_path: &Path) -> Result<(), PlatformError>;
    /// Uninstall the OpenDEV CA from the OS trust store.
    async fn remove_ca(&self, common_name: &str) -> Result<(), PlatformError>;
    /// Check if the CA is currently trusted.
    async fn is_trusted(&self, common_name: &str) -> Result<bool, PlatformError>;
}

/// Executes allow-listed privileged operations without running the GUI elevated.
#[async_trait]
pub trait Elevation: Send + Sync {
    /// Request OS elevation for a single allow-listed operation.
    async fn run_allowed(&self, op: AllowedElevatedOp) -> Result<(), PlatformError>;
}

/// Configures OS resolver routing for `.test` to OpenDEV's local DNS listener.
#[async_trait]
pub trait DnsResolverConfig: Send + Sync {
    /// Route `.test` queries to `127.0.0.1:<port>`.
    async fn enable_test_domain(&self, port: u16) -> Result<(), PlatformError>;
    /// Remove `.test` DNS routing configuration.
    async fn disable_test_domain(&self) -> Result<(), PlatformError>;
}

/// Ensures supervised child processes are bound to a process group / Job Object
/// and killed cleanly with OpenDEV so no orphan processes remain.
pub trait ProcessGroupController: Send + Sync {
    /// Configure a `tokio::process::Command` prior to spawning so the child gets its own group.
    fn configure_command(&self, cmd: &mut Command) -> Result<(), PlatformError>;
    /// Attach an already-spawned child PID to an OS lifecycle guard (e.g. Windows Job Object).
    fn attach_pid(&self, pid: u32) -> Result<Box<dyn ProcessGroupGuard>, PlatformError>;
    /// Terminate an entire process group / tree for the given PID.
    fn terminate_tree(&self, pid: u32) -> Result<(), PlatformError>;
}

/// RAII guard for a supervised child process tree.
pub trait ProcessGroupGuard: Send + Sync {
    /// Explicitly terminate the guarded process tree.
    fn kill_tree(&self) -> Result<(), PlatformError>;
}

/// Bundle of all OS platform capabilities for the current host.
pub struct PlatformBundle {
    /// Current host OS kind.
    pub os: OsKind,
    /// Hosts editor implementation.
    pub hosts: Box<dyn HostsEditor>,
    /// System service controller.
    pub services: Box<dyn ServiceController>,
    /// OS trust store controller.
    pub trust_store: Box<dyn TrustStore>,
    /// Allow-listed elevation runner.
    pub elevation: Box<dyn Elevation>,
    /// OS `.test` DNS routing config.
    pub dns: Box<dyn DnsResolverConfig>,
    /// Child process group / Job Object controller.
    pub process_group: Box<dyn ProcessGroupController>,
}
