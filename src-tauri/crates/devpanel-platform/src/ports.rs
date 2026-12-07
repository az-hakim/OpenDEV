//! Listening-port enumeration and process termination for the port monitor.

use std::collections::HashMap;

use devpanel_core::ListeningPort;
use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState};
use sysinfo::{Pid, System};

use crate::error::PlatformError;

/// List every TCP socket in `LISTEN` state with its owning process when visible.
pub fn list_listening_ports() -> Result<Vec<ListeningPort>, PlatformError> {
    let sockets = get_sockets_info(
        AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6,
        ProtocolFlags::TCP,
    )
    .map_err(|e| PlatformError::SocketEnumeration(e.to_string()))?;

    let mut system: Option<System> = None;
    let mut names: HashMap<u32, Option<String>> = HashMap::new();
    let mut ports = Vec::new();

    for socket in sockets {
        let ProtocolSocketInfo::Tcp(tcp) = socket.protocol_socket_info else {
            continue;
        };
        if tcp.state != TcpState::Listen {
            continue;
        }
        let pid = socket.associated_pids.first().copied();
        let process_name = pid.and_then(|pid| {
            names
                .entry(pid)
                .or_insert_with(|| {
                    let sys = system.get_or_insert_with(System::new_all);
                    sys.process(Pid::from_u32(pid))
                        .map(|p| p.name().to_string_lossy().to_string())
                })
                .clone()
        });
        ports.push(ListeningPort {
            address: tcp.local_addr.to_string(),
            port: tcp.local_port,
            pid,
            process_name,
        });
    }

    ports.sort_by_key(|p| (p.port, p.address.clone()));
    Ok(ports)
}

/// Send a termination signal to `pid`, refusing the pids OpenDEV must never touch.
pub fn kill_process(pid: u32) -> Result<(), PlatformError> {
    if pid <= 1 || pid == std::process::id() {
        return Err(PlatformError::CommandFailed(format!(
            "refusing to terminate protected pid {pid}"
        )));
    }

    #[cfg(unix)]
    {
        use nix::sys::signal::{kill, Signal};
        use nix::unistd::Pid as NixPid;
        kill(NixPid::from_raw(pid as i32), Signal::SIGTERM)
            .map_err(|e| PlatformError::CommandFailed(e.to_string()))?;
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, TerminateProcess, PROCESS_TERMINATE,
        };
        // SAFETY: the handle is opened for this pid only and closed before returning.
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if handle.is_null() {
                return Err(PlatformError::CommandFailed(format!(
                    "cannot open process {pid} for termination"
                )));
            }
            let terminated = TerminateProcess(handle, 1);
            CloseHandle(handle);
            if terminated == 0 {
                return Err(PlatformError::CommandFailed(format!(
                    "terminate process {pid} failed"
                )));
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_protected_pids() {
        assert!(kill_process(0).is_err());
        assert!(kill_process(1).is_err());
        assert!(kill_process(std::process::id()).is_err());
    }

    #[test]
    fn lists_the_test_listener() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind test listener");
        let port = listener.local_addr().expect("local addr").port();

        let ports = list_listening_ports().expect("list ports");
        let entry = ports
            .iter()
            .find(|p| p.port == port)
            .expect("own listener should be listed");
        assert_eq!(entry.pid, Some(std::process::id()));
    }
}
