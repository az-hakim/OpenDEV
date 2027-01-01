//! Project-local ORM detection and fixed allow-listed CLI execution.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use devpanel_core::orm::{cli_version, resolve_cli_script};
use devpanel_core::RuntimeKind;
use devpanel_core::{detect_site_orms, find_action, IpcError, OrmCommandOutput, OrmKind, SiteOrm};

use crate::state::AppState;

const ORM_COMMAND_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

/// Detect supported ORMs across all registered sites.
pub async fn list_site_orms(state: &AppState) -> Result<Vec<SiteOrm>, IpcError> {
    let db = state.db.clone();
    let sites = tokio::task::spawn_blocking(move || db.list_sites())
        .await
        .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))?
        .map_err(IpcError::from)?;
    tokio::task::spawn_blocking(move || {
        let mut found = Vec::new();
        for site in sites {
            found.extend(detect_site_orms(
                &site.id,
                &site.name,
                Path::new(&site.path),
            ));
        }
        found
    })
    .await
    .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))
}

/// Run an allow-listed action with a site's project-local ORM CLI.
pub async fn run_orm_action(
    state: &AppState,
    site_id: String,
    kind: OrmKind,
    action: String,
) -> Result<OrmCommandOutput, IpcError> {
    let known = find_action(kind, None, &action).or_else(|| find_action(kind, Some("8"), &action));
    if known.is_none() {
        return Err(IpcError::new(
            "ORM_ACTION_UNSUPPORTED",
            format!(
                "{} does not support the action '{action}'",
                kind.display_name()
            ),
        ));
    }

    let db = state.db.clone();
    let lookup_id = site_id.clone();
    let site = tokio::task::spawn_blocking(move || db.get_site(&lookup_id))
        .await
        .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))?
        .map_err(IpcError::from)?;

    let site_path = PathBuf::from(&site.path);
    if !site_path.is_dir() {
        return Err(IpcError::new(
            "SITE_PATH_MISSING",
            format!("{} is not a folder: {}", site.name, site_path.display()),
        ));
    }

    let cli_site = site_path.clone();
    let (script, version) = tokio::task::spawn_blocking(move || {
        let version = cli_version(&cli_site, kind);
        let script = resolve_cli_script(&cli_site, kind)?;
        Ok::<_, String>((script, version))
    })
    .await
    .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))?
    .map_err(|message| IpcError::new("ORM_CLI_MISSING", message))?;

    let spec = find_action(kind, version.as_deref(), &action).ok_or_else(|| {
        IpcError::new(
            "ORM_ACTION_UNSUPPORTED",
            format!(
                "{} {} does not support the action '{action}'",
                kind.display_name(),
                version.as_deref().unwrap_or("")
            ),
        )
    })?;

    let node = match crate::services::resolve_runtime_binary(state, RuntimeKind::Node).await {
        Ok((program, _)) => program,
        Err(_) => PathBuf::from(if cfg!(windows) { "node.exe" } else { "node" }),
    };

    let mut command = tokio::process::Command::new(&node);
    command
        .arg(&script)
        .args(spec.args)
        .current_dir(&site_path)
        .env("CI", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(path) = path_env(&node, &site_path) {
        command.env("PATH", path);
    }

    let output = match tokio::time::timeout(ORM_COMMAND_TIMEOUT, command.output()).await {
        Ok(Ok(output)) => output,
        Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(IpcError::new(
                "NODE_NOT_FOUND",
                "Node.js is required to run ORM CLIs; install Node.js from the App Store or make node available on PATH.",
            ))
        }
        Ok(Err(error)) => return Err(IpcError::new("ORM_EXEC_ERROR", error.to_string())),
        Err(_) => {
            return Err(IpcError::new(
                "ORM_TIMEOUT",
                format!(
                    "{} {} timed out after {} seconds",
                    kind.display_name(),
                    action,
                    ORM_COMMAND_TIMEOUT.as_secs()
                ),
            ))
        }
    };

    Ok(OrmCommandOutput {
        kind,
        action,
        success: output.status.success(),
        exit_code: output.status.code(),
        stdout: truncate_output(&output.stdout),
        stderr: truncate_output(&output.stderr),
    })
}

fn path_env(node: &Path, site_path: &Path) -> Option<std::ffi::OsString> {
    let mut entries = vec![site_path.join("node_modules").join(".bin")];
    if let Some(parent) = node.parent() {
        if !parent.as_os_str().is_empty() {
            entries.push(parent.to_path_buf());
        }
    }
    if let Some(existing) = std::env::var_os("PATH") {
        entries.extend(std::env::split_paths(&existing));
    }
    std::env::join_paths(entries).ok()
}

fn truncate_output(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    if text.len() <= MAX_OUTPUT_BYTES {
        return text.into_owned();
    }
    let mut end = MAX_OUTPUT_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… output truncated", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_long_output_cleanly() {
        let short = truncate_output(b"ok");
        assert_eq!(short, "ok");

        let long = "é".repeat(MAX_OUTPUT_BYTES);
        let truncated = truncate_output(long.as_bytes());
        assert!(truncated.ends_with("… output truncated"));
        assert!(truncated.len() <= MAX_OUTPUT_BYTES + "\n… output truncated".len());
    }
}
