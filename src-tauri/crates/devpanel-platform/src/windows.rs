use std::path::{Path, PathBuf};

use async_trait::async_trait;
use devpanel_core::OsKind;
use tokio::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_ALL_ACCESS};

use crate::error::PlatformError;
use crate::hosts::{remove_hosts_block, upsert_hosts_block};
use crate::traits::{
    AllowedElevatedOp, DnsResolverConfig, Elevation, HostsEditor, PlatformBundle,
    ProcessGroupController, ProcessGroupGuard, ServiceController, TrustStore,
};

struct WindowsHostsEditor {
    path: PathBuf,
}

#[async_trait]
impl HostsEditor for WindowsHostsEditor {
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

struct WindowsServiceController;

#[async_trait]
impl ServiceController for WindowsServiceController {
    async fn is_active(&self, service_name: &str) -> Result<bool, PlatformError> {
        let output = Command::new("sc")
            .args(["query", service_name])
            .output()
            .await?;
        let text = String::from_utf8_lossy(&output.stdout);
        Ok(output.status.success() && text.contains("RUNNING"))
    }

    async fn stop(&self, service_name: &str) -> Result<(), PlatformError> {
        let status = Command::new("sc")
            .args(["stop", service_name])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(format!(
                "sc stop {service_name} failed"
            )))
        }
    }

    async fn start(&self, service_name: &str) -> Result<(), PlatformError> {
        let status = Command::new("sc")
            .args(["start", service_name])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(format!(
                "sc start {service_name} failed"
            )))
        }
    }
}

struct WindowsTrustStore;

#[async_trait]
impl TrustStore for WindowsTrustStore {
    async fn install_ca(&self, cert_path: &Path) -> Result<(), PlatformError> {
        let cert = cert_path.to_string_lossy().to_string();
        let status = Command::new("certutil")
            .args(["-addstore", "-f", "Root", &cert])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(
                "certutil -addstore failed".to_string(),
            ))
        }
    }

    async fn remove_ca(&self, common_name: &str) -> Result<(), PlatformError> {
        let status = Command::new("certutil")
            .args(["-delstore", "Root", common_name])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(
                "certutil -delstore failed".to_string(),
            ))
        }
    }

    async fn is_trusted(&self, common_name: &str) -> Result<bool, PlatformError> {
        let status = Command::new("certutil")
            .args(["-verifystore", "Root", common_name])
            .status()
            .await?;
        Ok(status.success())
    }
}

struct WindowsElevation;

#[async_trait]
impl Elevation for WindowsElevation {
    async fn run_allowed(&self, op: AllowedElevatedOp) -> Result<(), PlatformError> {
        match op {
            AllowedElevatedOp::InstallRootCa { cert_path } => {
                WindowsTrustStore.install_ca(Path::new(&cert_path)).await
            }
            AllowedElevatedOp::RemoveRootCa { cert_common_name } => {
                WindowsTrustStore.remove_ca(&cert_common_name).await
            }
            AllowedElevatedOp::ConfigureTestDns { port } => {
                WindowsDnsResolverConfig.enable_test_domain(port).await
            }
            AllowedElevatedOp::RemoveTestDns => {
                WindowsDnsResolverConfig.disable_test_domain().await
            }
            AllowedElevatedOp::AllowLowPorts { .. } => Ok(()),
            AllowedElevatedOp::StopSystemService { unit_name } => {
                WindowsServiceController.stop(&unit_name).await
            }
            AllowedElevatedOp::StartSystemService { unit_name } => {
                WindowsServiceController.start(&unit_name).await
            }
        }
    }
}

struct WindowsDnsResolverConfig;

#[async_trait]
impl DnsResolverConfig for WindowsDnsResolverConfig {
    async fn enable_test_domain(&self, _port: u16) -> Result<(), PlatformError> {
        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Add-DnsClientNrptRule -Namespace '.test' -NameServers '127.0.0.1'",
            ])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::ElevationDenied(
                "Add-DnsClientNrptRule failed".to_string(),
            ))
        }
    }

    async fn disable_test_domain(&self) -> Result<(), PlatformError> {
        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-DnsClientNrptRule | Where-Object { $_.Namespace -eq '.test' } | Remove-DnsClientNrptRule -Force",
            ])
            .status()
            .await?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(
                "Remove-DnsClientNrptRule failed".to_string(),
            ))
        }
    }
}

struct WindowsJobGuard {
    job: HANDLE,
}

// SAFETY: Windows Job Object handles are kernel handles safe to send across threads and close on drop.
unsafe impl Send for WindowsJobGuard {}
unsafe impl Sync for WindowsJobGuard {}

impl ProcessGroupGuard for WindowsJobGuard {
    fn kill_tree(&self) -> Result<(), PlatformError> {
        // SAFETY: self.job is a valid Job Object handle owned by this guard.
        let ok = unsafe { TerminateJobObject(self.job, 1) };
        if ok == 0 {
            return Err(PlatformError::Io(std::io::Error::last_os_error()));
        }
        Ok(())
    }
}

impl Drop for WindowsJobGuard {
    fn drop(&mut self) {
        // SAFETY: Closing the Job Object handle triggers KILL_ON_JOB_CLOSE and releases the handle.
        unsafe {
            CloseHandle(self.job);
        }
    }
}

struct WindowsProcessGroupController;

impl ProcessGroupController for WindowsProcessGroupController {
    fn configure_command(&self, _cmd: &mut Command) -> Result<(), PlatformError> {
        Ok(())
    }

    fn attach_pid(&self, pid: u32) -> Result<Box<dyn ProcessGroupGuard>, PlatformError> {
        // SAFETY: CreateJobObjectW, SetInformationJobObject, OpenProcess, and AssignProcessToJobObject
        // are invoked with properly sized structs and valid handles checked for null/zero returns.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err(PlatformError::Io(std::io::Error::last_os_error()));
            }

            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let info_size =
                u32::try_from(std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>())
                    .unwrap_or(0);
            if SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::addr_of!(info).cast(),
                info_size,
            ) == 0
            {
                let err = std::io::Error::last_os_error();
                CloseHandle(job);
                return Err(PlatformError::Io(err));
            }

            let proc_handle = OpenProcess(PROCESS_ALL_ACCESS, 0, pid);
            if proc_handle.is_null() {
                let err = std::io::Error::last_os_error();
                CloseHandle(job);
                return Err(PlatformError::Io(err));
            }

            let assigned = AssignProcessToJobObject(job, proc_handle);
            CloseHandle(proc_handle);
            if assigned == 0 {
                let err = std::io::Error::last_os_error();
                CloseHandle(job);
                return Err(PlatformError::Io(err));
            }

            Ok(Box::new(WindowsJobGuard { job }))
        }
    }

    fn terminate_tree(&self, pid: u32) -> Result<(), PlatformError> {
        let status = std::process::Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(PlatformError::CommandFailed(format!(
                "taskkill /PID {pid} failed"
            )))
        }
    }
}

/// Build the Windows platform service bundle.
#[must_use]
pub fn current_platform() -> PlatformBundle {
    let system_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
    let hosts_path = PathBuf::from(system_root)
        .join("System32")
        .join("drivers")
        .join("etc")
        .join("hosts");

    PlatformBundle {
        os: OsKind::Windows,
        hosts: Box::new(WindowsHostsEditor { path: hosts_path }),
        services: Box::new(WindowsServiceController),
        trust_store: Box::new(WindowsTrustStore),
        elevation: Box::new(WindowsElevation),
        dns: Box::new(WindowsDnsResolverConfig),
        process_group: Box::new(WindowsProcessGroupController),
    }
}
