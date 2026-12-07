use std::path::{Path, PathBuf};

use async_trait::async_trait;
use devpanel_core::OsKind;
use nix::sys::signal::{killpg, Signal};
use nix::unistd::Pid;
use tokio::process::Command;

use crate::error::PlatformError;
use crate::hosts::{remove_hosts_block, upsert_hosts_block};
use crate::traits::{
    AllowedElevatedOp, DnsResolverConfig, Elevation, HostsEditor, PlatformBundle,
    ProcessGroupController, ProcessGroupGuard, ServiceController, TrustStore,
};

struct MacHostsEditor {
    path: PathBuf,
}

#[async_trait]
impl HostsEditor for MacHostsEditor {
    async fn set_domains(&self, domains: &[String]) -> Result<(), PlatformError> {
        let path = self.path.clone();
        let domains = domains.to_vec();
        tokio::task::spawn_blocking(move || {
            let existing = std::fs::read_to_string(&path).unwrap_or_default();
            let updated = upsert_hosts_block(&existing, &domains);
            std::fs::write(&path, updated)?;
            Ok(())
        })
        .await
        .map_err(|e| PlatformError::CommandFailed(e.to_string()))?
    }

    async fn clear(&self) -> Result<(), PlatformError> {
        let path = self.path.clone();
        tokio::task::spawn_blocking(move || {
            if path.exists() {
                let existing = std::fs::read_to_string(&path)?;
                std::fs::write(&path, remove_hosts_block(&existing))?;
            }
            Ok(())
        })
        .await
        .map_err(|e| PlatformError::CommandFailed(e.to_string()))?
    }
}

struct MacServiceController;

#[async_trait]
impl ServiceController for MacServiceController {
    async fn is_active(&self, service_name: &str) -> Result<bool, PlatformError> {
        let out = Command::new("launchctl")
            .args(["list", service_name])
            .status()
            .await?;
        Ok(out.success())
    }

    async fn stop(&self, service_name: &str) -> Result<(), PlatformError> {
        let out = Command::new("brew")
            .args(["services", "stop", service_name])
            .status()
            .await?;
        if out.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(format!(
                "brew services stop {service_name} failed"
            )))
        }
    }

    async fn start(&self, service_name: &str) -> Result<(), PlatformError> {
        let out = Command::new("brew")
            .args(["services", "start", service_name])
            .status()
            .await?;
        if out.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(format!(
                "brew services start {service_name} failed"
            )))
        }
    }
}

struct MacTrustStore;

#[async_trait]
impl TrustStore for MacTrustStore {
    async fn install_ca(&self, cert_path: &Path) -> Result<(), PlatformError> {
        let cert = cert_path.to_string_lossy().to_string();
        let status = Command::new("security")
            .args([
                "add-trusted-cert",
                "-d",
                "-r",
                "trustRoot",
                "-k",
                "/Library/Keychains/System.keychain",
                &cert,
            ])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(
                "security add-trusted-cert failed".to_string(),
            ))
        }
    }

    async fn remove_ca(&self, common_name: &str) -> Result<(), PlatformError> {
        let status = Command::new("security")
            .args([
                "delete-certificate",
                "-c",
                common_name,
                "/Library/Keychains/System.keychain",
            ])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(
                "security delete-certificate failed".to_string(),
            ))
        }
    }

    async fn is_trusted(&self, common_name: &str) -> Result<bool, PlatformError> {
        let status = Command::new("security")
            .args([
                "find-certificate",
                "-c",
                common_name,
                "/Library/Keychains/System.keychain",
            ])
            .status()
            .await?;
        Ok(status.success())
    }
}

struct MacElevation;

#[async_trait]
impl Elevation for MacElevation {
    async fn run_allowed(&self, op: AllowedElevatedOp) -> Result<(), PlatformError> {
        match op {
            AllowedElevatedOp::InstallRootCa { cert_path } => {
                MacTrustStore.install_ca(Path::new(&cert_path)).await
            }
            AllowedElevatedOp::RemoveRootCa { cert_common_name } => {
                MacTrustStore.remove_ca(&cert_common_name).await
            }
            AllowedElevatedOp::ConfigureTestDns { port } => {
                MacDnsResolverConfig.enable_test_domain(port).await
            }
            AllowedElevatedOp::RemoveTestDns => MacDnsResolverConfig.disable_test_domain().await,
            AllowedElevatedOp::AllowLowPorts { .. } => Err(PlatformError::Unsupported(
                "low-port capabilities are not used on macOS".to_string(),
            )),
            AllowedElevatedOp::StopSystemService { unit_name } => {
                MacServiceController.stop(&unit_name).await
            }
            AllowedElevatedOp::StartSystemService { unit_name } => {
                MacServiceController.start(&unit_name).await
            }
        }
    }
}

struct MacDnsResolverConfig;

#[async_trait]
impl DnsResolverConfig for MacDnsResolverConfig {
    async fn enable_test_domain(&self, port: u16) -> Result<(), PlatformError> {
        let script = format!(
            "do shell script \"mkdir -p /etc/resolver && printf 'nameserver 127.0.0.1\\nport {port}\\n' > /etc/resolver/test\" with administrator privileges"
        );
        let status = Command::new("osascript")
            .args(["-e", &script])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(
                "failed to create /etc/resolver/test".to_string(),
            ))
        }
    }

    async fn disable_test_domain(&self) -> Result<(), PlatformError> {
        let status = Command::new("osascript")
            .args([
                "-e",
                "do shell script \"rm -f /etc/resolver/test\" with administrator privileges",
            ])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(
                "failed to remove /etc/resolver/test".to_string(),
            ))
        }
    }
}

struct MacProcessGroupController;

struct MacProcessGroupGuard {
    pgid: i32,
}

impl ProcessGroupGuard for MacProcessGroupGuard {
    fn kill_tree(&self) -> Result<(), PlatformError> {
        if self.pgid <= 0 {
            return Ok(());
        }
        match killpg(Pid::from_raw(self.pgid), Signal::SIGKILL) {
            Ok(()) | Err(nix::errno::Errno::ESRCH) => Ok(()),
            Err(err) => Err(PlatformError::CommandFailed(format!(
                "killpg({}) failed: {err}",
                self.pgid
            ))),
        }
    }
}

impl Drop for MacProcessGroupGuard {
    fn drop(&mut self) {
        let _ = self.kill_tree();
    }
}

impl ProcessGroupController for MacProcessGroupController {
    fn configure_command(&self, cmd: &mut Command) -> Result<(), PlatformError> {
        cmd.process_group(0);
        Ok(())
    }

    fn attach_pid(&self, pid: u32) -> Result<Box<dyn ProcessGroupGuard>, PlatformError> {
        let pgid = i32::try_from(pid).map_err(|_| {
            PlatformError::CommandFailed("process ID exceeds i32 range".to_string())
        })?;
        Ok(Box::new(MacProcessGroupGuard { pgid }))
    }

    fn terminate_tree(&self, pid: u32) -> Result<(), PlatformError> {
        let pgid = i32::try_from(pid).map_err(|_| {
            PlatformError::CommandFailed("process ID exceeds i32 range".to_string())
        })?;
        MacProcessGroupGuard { pgid }.kill_tree()
    }
}

/// Build the macOS platform service bundle.
#[must_use]
pub fn current_platform() -> PlatformBundle {
    PlatformBundle {
        os: OsKind::MacOs,
        hosts: Box::new(MacHostsEditor {
            path: PathBuf::from("/etc/hosts"),
        }),
        services: Box::new(MacServiceController),
        trust_store: Box::new(MacTrustStore),
        elevation: Box::new(MacElevation),
        dns: Box::new(MacDnsResolverConfig),
        process_group: Box::new(MacProcessGroupController),
    }
}
