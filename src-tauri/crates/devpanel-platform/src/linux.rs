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

struct LinuxHostsEditor {
    path: PathBuf,
}

#[async_trait]
impl HostsEditor for LinuxHostsEditor {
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
                let cleaned = remove_hosts_block(&existing);
                std::fs::write(&path, cleaned)?;
            }
            Ok(())
        })
        .await
        .map_err(|e| PlatformError::CommandFailed(e.to_string()))?
    }
}

struct LinuxServiceController;

#[async_trait]
impl ServiceController for LinuxServiceController {
    async fn is_active(&self, service_name: &str) -> Result<bool, PlatformError> {
        let out = Command::new("systemctl")
            .args(["is-active", "--quiet", service_name])
            .status()
            .await?;
        Ok(out.success())
    }

    async fn stop(&self, service_name: &str) -> Result<(), PlatformError> {
        let status = Command::new("pkexec")
            .args(["systemctl", "stop", service_name])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(format!(
                "failed to stop unit {service_name}"
            )))
        }
    }

    async fn start(&self, service_name: &str) -> Result<(), PlatformError> {
        let status = Command::new("pkexec")
            .args(["systemctl", "start", service_name])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(format!(
                "failed to start unit {service_name}"
            )))
        }
    }
}

struct LinuxTrustStore;

#[async_trait]
impl TrustStore for LinuxTrustStore {
    async fn install_ca(&self, cert_path: &Path) -> Result<(), PlatformError> {
        let dest = PathBuf::from("/etc/pki/ca-trust/source/anchors/opendev-ca.pem");
        let src = cert_path.to_string_lossy().to_string();
        let dest_str = dest.to_string_lossy().to_string();
        let status = Command::new("pkexec")
            .args(["cp", &src, &dest_str])
            .status()
            .await?;
        if !status.success() {
            return Err(PlatformError::ElevationDenied(
                "copying root CA to anchors failed".to_string(),
            ));
        }
        let update = Command::new("pkexec")
            .args(["update-ca-trust", "extract"])
            .status()
            .await?;
        if update.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(
                "update-ca-trust failed".to_string(),
            ))
        }
    }

    async fn remove_ca(&self, _common_name: &str) -> Result<(), PlatformError> {
        let dest = "/etc/pki/ca-trust/source/anchors/opendev-ca.pem";
        if Path::new(dest).exists() {
            let status = Command::new("pkexec")
                .args(["rm", "-f", dest])
                .status()
                .await?;
            if !status.success() {
                return Err(PlatformError::ElevationDenied(
                    "removing root CA anchor failed".to_string(),
                ));
            }
            let _ = Command::new("pkexec")
                .args(["update-ca-trust", "extract"])
                .status()
                .await?;
        }
        Ok(())
    }

    async fn is_trusted(&self, _common_name: &str) -> Result<bool, PlatformError> {
        Ok(Path::new("/etc/pki/ca-trust/source/anchors/opendev-ca.pem").exists())
    }
}

struct LinuxElevation;

#[async_trait]
impl Elevation for LinuxElevation {
    async fn run_allowed(&self, op: AllowedElevatedOp) -> Result<(), PlatformError> {
        match op {
            AllowedElevatedOp::InstallRootCa { cert_path } => {
                LinuxTrustStore.install_ca(Path::new(&cert_path)).await
            }
            AllowedElevatedOp::RemoveRootCa { cert_common_name } => {
                LinuxTrustStore.remove_ca(&cert_common_name).await
            }
            AllowedElevatedOp::ConfigureTestDns { port } => {
                LinuxDnsResolverConfig.enable_test_domain(port).await
            }
            AllowedElevatedOp::RemoveTestDns => LinuxDnsResolverConfig.disable_test_domain().await,
            AllowedElevatedOp::AllowLowPorts { binary_path } => {
                let status = Command::new("pkexec")
                    .args(["setcap", "cap_net_bind_service=+ep", &binary_path])
                    .status()
                    .await?;
                if status.success() {
                    Ok(())
                } else {
                    Err(PlatformError::ElevationDenied(
                        "setcap cap_net_bind_service failed".to_string(),
                    ))
                }
            }
            AllowedElevatedOp::StopSystemService { unit_name } => {
                LinuxServiceController.stop(&unit_name).await
            }
            AllowedElevatedOp::StartSystemService { unit_name } => {
                LinuxServiceController.start(&unit_name).await
            }
        }
    }
}

struct LinuxDnsResolverConfig;

#[async_trait]
impl DnsResolverConfig for LinuxDnsResolverConfig {
    async fn enable_test_domain(&self, port: u16) -> Result<(), PlatformError> {
        let addr = format!("127.0.0.1:{port}");
        let status = Command::new("pkexec")
            .args(["resolvectl", "dns", "lo", &addr])
            .status()
            .await?;
        if !status.success() {
            return Err(PlatformError::ElevationDenied(
                "resolvectl dns failed".to_string(),
            ));
        }
        let domain_status = Command::new("pkexec")
            .args(["resolvectl", "domain", "lo", "~test"])
            .status()
            .await?;
        if domain_status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(
                "resolvectl domain ~test failed".to_string(),
            ))
        }
    }

    async fn disable_test_domain(&self) -> Result<(), PlatformError> {
        let status = Command::new("pkexec")
            .args(["resolvectl", "revert", "lo"])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(
                "resolvectl revert lo failed".to_string(),
            ))
        }
    }
}

struct UnixProcessGroupController;

struct UnixProcessGroupGuard {
    pgid: i32,
}

impl ProcessGroupGuard for UnixProcessGroupGuard {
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

impl Drop for UnixProcessGroupGuard {
    fn drop(&mut self) {
        let _ = self.kill_tree();
    }
}

impl ProcessGroupController for UnixProcessGroupController {
    fn configure_command(&self, cmd: &mut Command) -> Result<(), PlatformError> {
        // Put child in its own process group so terminating the PGID kills all descendants.
        cmd.process_group(0);
        Ok(())
    }

    fn attach_pid(&self, pid: u32) -> Result<Box<dyn ProcessGroupGuard>, PlatformError> {
        let pgid = i32::try_from(pid).map_err(|_| {
            PlatformError::CommandFailed("process ID exceeds i32 range".to_string())
        })?;
        Ok(Box::new(UnixProcessGroupGuard { pgid }))
    }

    fn terminate_tree(&self, pid: u32) -> Result<(), PlatformError> {
        let pgid = i32::try_from(pid).map_err(|_| {
            PlatformError::CommandFailed("process ID exceeds i32 range".to_string())
        })?;
        UnixProcessGroupGuard { pgid }.kill_tree()
    }
}

/// Build the Linux platform service bundle.
#[must_use]
pub fn current_platform() -> PlatformBundle {
    PlatformBundle {
        os: OsKind::Linux,
        hosts: Box::new(LinuxHostsEditor {
            path: PathBuf::from("/etc/hosts"),
        }),
        services: Box::new(LinuxServiceController),
        trust_store: Box::new(LinuxTrustStore),
        elevation: Box::new(LinuxElevation),
        dns: Box::new(LinuxDnsResolverConfig),
        process_group: Box::new(UnixProcessGroupController),
    }
}
