//! Process supervisor with log capture, PID tracking, health checks, and orphan-free shutdown.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;

use chrono::Utc;
use devpanel_core::{AppDatabase, LogEntry, LogLevel, LogStream, RestartPolicy, ServiceStatus};
use devpanel_platform::{ProcessGroupController, ProcessGroupGuard};
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{broadcast, Mutex};

const MAX_BUFFERED_LOGS: usize = 500;

/// Errors returned by the process supervisor.
#[derive(Debug, Error)]
pub enum SupervisorError {
    /// Failed to spawn or manage OS process.
    #[error("process error: {0}")]
    Io(#[from] std::io::Error),

    /// Platform process-group control failed.
    #[error("platform process-group error: {0}")]
    Platform(#[from] devpanel_platform::PlatformError),

    /// Core database error.
    #[error("database error: {0}")]
    Core(#[from] devpanel_core::CoreError),

    /// Service is already running.
    #[error("service '{0}' is already running")]
    AlreadyRunning(String),

    /// Service is not currently running.
    #[error("service '{0}' is not running")]
    NotRunning(String),
}

/// Specification for launching a supervised child process.
#[derive(Debug, Clone)]
pub struct ProcessSpec {
    /// Executable path.
    pub program: PathBuf,
    /// Arguments passed directly to `Command::args` (never shell-interpolated).
    pub args: Vec<String>,
    /// Optional working directory.
    pub working_dir: Option<PathBuf>,
    /// Extra environment variables.
    pub env: Vec<(String, String)>,
    /// Log file where stdout/stderr lines are persisted.
    pub log_file: PathBuf,
    /// Restart policy.
    pub restart_policy: RestartPolicy,
}

struct RunningChild {
    pid: u32,
    guard: Box<dyn ProcessGroupGuard>,
    stop_tx: tokio::sync::oneshot::Sender<()>,
}

/// Supervises managed local services, captures logs, and prevents orphaned children.
pub struct Supervisor {
    db: AppDatabase,
    process_group: Arc<dyn ProcessGroupController>,
    children: Arc<Mutex<HashMap<String, RunningChild>>>,
    logs: Arc<Mutex<VecDeque<LogEntry>>>,
    log_tx: broadcast::Sender<LogEntry>,
}

impl Supervisor {
    /// Create a new [`Supervisor`].
    #[must_use]
    pub fn new(db: AppDatabase, process_group: Box<dyn ProcessGroupController>) -> Self {
        let (log_tx, _) = broadcast::channel(256);
        Self {
            db,
            process_group: Arc::from(process_group),
            children: Arc::new(Mutex::new(HashMap::new())),
            logs: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_BUFFERED_LOGS))),
            log_tx,
        }
    }

    /// Subscribe to live log lines emitted by any supervised process.
    #[must_use]
    pub fn subscribe_logs(&self) -> broadcast::Receiver<LogEntry> {
        self.log_tx.subscribe()
    }

    /// Return recent buffered log entries, optionally filtered by `service_id`.
    pub async fn recent_logs(&self, service_id: Option<&str>, limit: usize) -> Vec<LogEntry> {
        let guard = self.logs.lock().await;
        guard
            .iter()
            .rev()
            .filter(|entry| service_id.is_none_or(|id| entry.service_id == id))
            .take(limit)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }

    /// Emit a synthetic system log entry (stored in buffer and broadcast).
    pub async fn record_system_log(
        &self,
        service_id: impl Into<String>,
        level: LogLevel,
        message: impl Into<String>,
    ) {
        let entry = LogEntry {
            timestamp: Utc::now().to_rfc3339(),
            service_id: service_id.into(),
            stream: LogStream::System,
            level,
            message: message.into(),
        };
        Self::push_log(&self.logs, &self.log_tx, entry).await;
    }

    async fn push_log(
        logs: &Arc<Mutex<VecDeque<LogEntry>>>,
        log_tx: &broadcast::Sender<LogEntry>,
        entry: LogEntry,
    ) {
        {
            let mut buf = logs.lock().await;
            if buf.len() >= MAX_BUFFERED_LOGS {
                buf.pop_front();
            }
            buf.push_back(entry.clone());
        }
        let _ = log_tx.send(entry);
    }

    /// Spawn and supervise a child process for `service_id`.
    pub async fn start_process(
        &self,
        service_id: &str,
        spec: ProcessSpec,
    ) -> Result<u32, SupervisorError> {
        {
            let guard = self.children.lock().await;
            if guard.contains_key(service_id) {
                return Err(SupervisorError::AlreadyRunning(service_id.to_string()));
            }
        }

        if let Some(parent) = spec.log_file.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        // Open the log before spawning so a log-file error cannot leave an untracked child.
        let log_file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&spec.log_file)
            .await?;

        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(dir) = &spec.working_dir {
            cmd.current_dir(dir);
        }
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        self.process_group.configure_command(&mut cmd)?;

        let mut child = cmd.spawn()?;
        let pid = child.id().unwrap_or(0);
        let group_guard = match self.process_group.attach_pid(pid) {
            Ok(guard) => guard,
            Err(error) => {
                let _ = child.start_kill();
                let _ = child.wait().await;
                return Err(error.into());
            }
        };

        let log_path_str = spec.log_file.to_string_lossy().to_string();
        let db = self.db.clone();
        let sid_db = service_id.to_string();
        let log_path_db = log_path_str.clone();
        tokio::task::spawn_blocking(move || {
            let _ = db.update_service_runtime(
                &sid_db,
                ServiceStatus::Running,
                Some(pid),
                Some(&log_path_db),
            );
        })
        .await
        .ok();

        let (stop_tx, mut stop_rx) = tokio::sync::oneshot::channel::<()>();
        let shared_file = Arc::new(Mutex::new(log_file));

        if let Some(stdout) = child.stdout.take() {
            Self::spawn_log_pump(
                service_id.to_string(),
                LogStream::Stdout,
                stdout,
                Arc::clone(&shared_file),
                Arc::clone(&self.logs),
                self.log_tx.clone(),
            );
        }
        if let Some(stderr) = child.stderr.take() {
            Self::spawn_log_pump(
                service_id.to_string(),
                LogStream::Stderr,
                stderr,
                Arc::clone(&shared_file),
                Arc::clone(&self.logs),
                self.log_tx.clone(),
            );
        }

        {
            let mut guard = self.children.lock().await;
            guard.insert(
                service_id.to_string(),
                RunningChild {
                    pid,
                    guard: group_guard,
                    stop_tx,
                },
            );
        }

        self.record_system_log(
            service_id,
            LogLevel::Info,
            format!("Started process (PID {pid})"),
        )
        .await;

        let children_map = Arc::clone(&self.children);
        let db_exit = self.db.clone();
        let logs_exit = Arc::clone(&self.logs);
        let log_tx_exit = self.log_tx.clone();
        let sid_exit = service_id.to_string();
        let watched_pid = pid;

        tokio::spawn(async move {
            tokio::select! {
                _ = &mut stop_rx => {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                }
                status = child.wait() => {
                    // Only the waiter that still owns this exact child may update state; a
                    // stop followed by a fresh start for the same service id must not be clobbered.
                    let removed = {
                        let mut map = children_map.lock().await;
                        if map.get(&sid_exit).is_some_and(|child| child.pid == watched_pid) {
                            map.remove(&sid_exit)
                        } else {
                            None
                        }
                    };
                    let Some(removed) = removed else {
                        return;
                    };
                    let _ = removed.guard.kill_tree();
                    drop(removed);

                    let (next_status, level, msg) = match status {
                        Ok(exit) if exit.success() => (
                            ServiceStatus::Stopped,
                            LogLevel::Info,
                            format!("Process exited cleanly ({exit})"),
                        ),
                        Ok(exit) => (
                            ServiceStatus::Error,
                            LogLevel::Error,
                            format!("Process exited with status {exit}"),
                        ),
                        Err(err) => (
                            ServiceStatus::Error,
                            LogLevel::Error,
                            format!("Wait failed: {err}"),
                        ),
                    };

                    let sid_clone = sid_exit.clone();
                    let _ = tokio::task::spawn_blocking(move || {
                        let _ = db_exit.update_service_runtime(&sid_clone, next_status, None, None);
                    })
                    .await;

                    Self::push_log(
                        &logs_exit,
                        &log_tx_exit,
                        LogEntry {
                            timestamp: Utc::now().to_rfc3339(),
                            service_id: sid_exit,
                            stream: LogStream::System,
                            level,
                            message: msg,
                        },
                    )
                    .await;
                }
            }
        });

        Ok(pid)
    }

    fn spawn_log_pump<R>(
        service_id: String,
        stream: LogStream,
        reader: R,
        file: Arc<Mutex<tokio::fs::File>>,
        logs: Arc<Mutex<VecDeque<LogEntry>>>,
        log_tx: broadcast::Sender<LogEntry>,
    ) where
        R: tokio::io::AsyncRead + Unpin + Send + 'static,
    {
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let ts = Utc::now().to_rfc3339();
                let formatted = format!("[{ts}] {line}\n");
                {
                    let mut f = file.lock().await;
                    let _ = f.write_all(formatted.as_bytes()).await;
                }
                let level = match stream {
                    LogStream::Stderr => LogLevel::Warn,
                    LogStream::Stdout | LogStream::System => LogLevel::Info,
                };
                Self::push_log(
                    &logs,
                    &log_tx,
                    LogEntry {
                        timestamp: ts,
                        service_id: service_id.clone(),
                        stream,
                        level,
                        message: line,
                    },
                )
                .await;
            }
        });
    }

    /// Stop a supervised process and its entire process tree cleanly.
    pub async fn stop_process(&self, service_id: &str) -> Result<(), SupervisorError> {
        let running = {
            let mut guard = self.children.lock().await;
            guard.remove(service_id)
        }
        .ok_or_else(|| SupervisorError::NotRunning(service_id.to_string()))?;

        let _ = running.guard.kill_tree();
        let _ = running.stop_tx.send(());

        let db = self.db.clone();
        let sid = service_id.to_string();
        let _ = tokio::task::spawn_blocking(move || {
            let _ = db.update_service_runtime(&sid, ServiceStatus::Stopped, None, None);
        })
        .await;

        self.record_system_log(
            service_id,
            LogLevel::Info,
            format!("Stopped process tree (PID {})", running.pid),
        )
        .await;

        Ok(())
    }

    /// Check whether a service currently has an active supervised child.
    pub async fn is_running(&self, service_id: &str) -> bool {
        self.children.lock().await.contains_key(service_id)
    }

    /// Stop all running supervised processes (used on graceful shutdown).
    pub async fn stop_all(&self) {
        let keys: Vec<String> = {
            let guard = self.children.lock().await;
            guard.keys().cloned().collect()
        };
        for key in keys {
            let _ = self.stop_process(&key).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn log_open_failure_does_not_start_or_track_a_child() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let db = AppDatabase::open_in_memory().expect("db");
        let platform = devpanel_platform::current_platform();
        let supervisor = Supervisor::new(db, platform.process_group);
        // A directory at the log path makes OpenOptions::open fail before spawn.
        let log_path = tmp.path().join("not-a-file");
        tokio::fs::create_dir(&log_path).await.expect("mkdir");
        let (program, args) = if platform.os == devpanel_core::OsKind::Windows {
            (
                PathBuf::from("cmd"),
                vec!["/C".to_string(), "exit 0".to_string()],
            )
        } else {
            (
                PathBuf::from("sh"),
                vec!["-c".to_string(), "sleep 5".to_string()],
            )
        };
        let error = supervisor
            .start_process(
                "caddy",
                ProcessSpec {
                    program,
                    args,
                    working_dir: None,
                    env: Vec::new(),
                    log_file: log_path,
                    restart_policy: RestartPolicy::OnFailure,
                },
            )
            .await
            .expect_err("log open should fail");
        assert!(matches!(error, SupervisorError::Io(_)));
        assert!(!supervisor.is_running("caddy").await);
    }

    #[tokio::test]
    async fn supervises_dummy_process_captures_logs_and_stops_cleanly() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let db = AppDatabase::open_in_memory().expect("db");
        let platform = devpanel_platform::current_platform();
        let supervisor = Supervisor::new(db.clone(), platform.process_group);

        let log_file = tmp.path().join("caddy.log");

        // Cross-platform dummy process that prints a line and sleeps briefly.
        let (program, args) = if platform.os == devpanel_core::OsKind::Windows {
            (
                PathBuf::from("cmd"),
                vec![
                    "/C".to_string(),
                    "echo opendev-supervisor-ok && ping -n 6 127.0.0.1 >nul".to_string(),
                ],
            )
        } else {
            (
                PathBuf::from("sh"),
                vec![
                    "-c".to_string(),
                    "echo opendev-supervisor-ok; sleep 5".to_string(),
                ],
            )
        };

        let pid = supervisor
            .start_process(
                "caddy",
                ProcessSpec {
                    program,
                    args,
                    working_dir: None,
                    env: Vec::new(),
                    log_file: log_file.clone(),
                    restart_policy: RestartPolicy::Never,
                },
            )
            .await
            .expect("start dummy process");
        assert!(pid > 0);
        assert!(supervisor.is_running("caddy").await);

        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        let logs = supervisor.recent_logs(Some("caddy"), 20).await;
        assert!(
            logs.iter()
                .any(|l| l.message.contains("opendev-supervisor-ok")),
            "expected captured stdout log, got: {logs:?}"
        );

        supervisor
            .stop_process("caddy")
            .await
            .expect("stop process");
        assert!(!supervisor.is_running("caddy").await);

        let disk_logs = std::fs::read_to_string(&log_file).expect("read log file");
        assert!(disk_logs.contains("opendev-supervisor-ok"));
    }
}
