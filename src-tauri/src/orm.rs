//! ORM detection, project-local/global CLI execution, seeds, and global npm installers.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use devpanel_core::orm::{
    cli_version, global_cli_version, global_orms, package_name, resolve_action_args,
    resolve_cli_script, resolve_global_cli_script, seed_script,
};
use devpanel_core::{
    detect_site_orms_with_global, find_action, GlobalOrmCli, IpcError, OrmCommandOutput, OrmKind,
    RuntimeKind, SiteOrm,
};

use crate::state::AppState;

const ORM_COMMAND_TIMEOUT: Duration = Duration::from_secs(180);
const ORM_INSTALL_TIMEOUT: Duration = Duration::from_secs(300);
const MAX_OUTPUT_BYTES: usize = 64 * 1024;

/// Detect supported ORMs across all registered sites.
pub async fn list_site_orms(state: &AppState) -> Result<Vec<SiteOrm>, IpcError> {
    let db = state.db.clone();
    let sites = tokio::task::spawn_blocking(move || db.list_sites())
        .await
        .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))?
        .map_err(IpcError::from)?;
    let global_prefix = state.paths.global_orms_dir();
    tokio::task::spawn_blocking(move || {
        let mut found = Vec::new();
        for site in sites {
            found.extend(detect_site_orms_with_global(
                &site.id,
                &site.name,
                Path::new(&site.path),
                Some(&global_prefix),
            ));
        }
        found
    })
    .await
    .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))
}

/// List ORM CLIs installed in OpenDEV's managed global npm prefix.
pub async fn list_global_orms(state: &AppState) -> Result<Vec<GlobalOrmCli>, IpcError> {
    let prefix = state.paths.global_orms_dir();
    tokio::task::spawn_blocking(move || global_orms(&prefix))
        .await
        .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))
}

/// Install the latest version of an allow-listed ORM CLI into OpenDEV's global prefix.
pub async fn install_global_orm(
    state: &AppState,
    kind: OrmKind,
) -> Result<OrmCommandOutput, IpcError> {
    ensure_orms_dirs(state).await?;
    let prefix = state.paths.global_orms_dir();
    let launch = npm_launch(state).await?;
    let args = global_install_args(&prefix, package_name(kind));
    run_npm(
        state,
        launch,
        &prefix,
        args,
        "install",
        kind,
        ORM_INSTALL_TIMEOUT,
        None,
    )
    .await
}

/// Uninstall an ORM CLI from OpenDEV's managed global prefix.
pub async fn uninstall_global_orm(
    state: &AppState,
    kind: OrmKind,
) -> Result<OrmCommandOutput, IpcError> {
    ensure_orms_dirs(state).await?;
    let prefix = state.paths.global_orms_dir();
    let launch = npm_launch(state).await?;
    let args = global_uninstall_args(&prefix, package_name(kind));
    run_npm(
        state,
        launch,
        &prefix,
        args,
        "uninstall",
        kind,
        ORM_INSTALL_TIMEOUT,
        None,
    )
    .await
}

/// Run an allow-listed action with a project-local or managed global ORM CLI.
pub async fn run_orm_action(
    state: &AppState,
    site_id: String,
    kind: OrmKind,
    action: String,
) -> Result<OrmCommandOutput, IpcError> {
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

    // Project seed scripts are an allow-listed npm script name and need no ORM CLI.
    if action == "run-seed" {
        let seed_site = site_path.clone();
        let script_name = tokio::task::spawn_blocking(move || seed_script(&seed_site))
            .await
            .map_err(|error| IpcError::new("TASK_JOIN_ERROR", error.to_string()))?
            .ok_or_else(|| {
                IpcError::new(
                    "ORM_SEED_MISSING",
                    format!("{} has no db:seed or seed npm script", site.name),
                )
            })?;
        return run_seed_script(state, &site_path, kind, action, &script_name).await;
    }

    let global_prefix = state.paths.global_orms_dir();
    let resolve_site = site_path.clone();
    let (script, version) =
        tokio::task::spawn_blocking(move || match resolve_cli_script(&resolve_site, kind) {
            Ok(script) => Ok((script, cli_version(&resolve_site, kind))),
            Err(local_error) => match resolve_global_cli_script(&global_prefix, kind) {
                Ok(script) => Ok((script, global_cli_version(&global_prefix, kind))),
                Err(_) => Err(local_error),
            },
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
    let args = resolve_action_args(spec, &site_path)
        .map_err(|message| IpcError::new("ORM_CONFIG_MISSING", message))?;

    let node = resolve_node(state).await;
    let prefix = state.paths.global_orms_dir();
    let mut command = tokio::process::Command::new(&node);
    command
        .arg(&script)
        .args(&args)
        .current_dir(&site_path)
        .env("CI", "1")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if site_path.join("node_modules").is_dir() {
        command.env("NODE_PATH", site_path.join("node_modules"));
    }
    if let Some(path) = build_path(&node, Some(&site_path), &prefix) {
        command.env("PATH", path);
    }

    let output = run_process(
        command,
        ORM_COMMAND_TIMEOUT,
        "NODE_NOT_FOUND",
        "Node.js is required to run ORM CLIs; install Node.js from the App Store or make node available on PATH.",
        format!(
            "{} {action} timed out after {} seconds",
            kind.display_name(),
            ORM_COMMAND_TIMEOUT.as_secs()
        ),
    )
    .await?;

    Ok(output_from(kind, action, output))
}

async fn run_seed_script(
    state: &AppState,
    site_path: &Path,
    kind: OrmKind,
    action: String,
    script_name: &str,
) -> Result<OrmCommandOutput, IpcError> {
    ensure_orms_dirs(state).await?;
    let launch = npm_launch(state).await?;
    let prefix = state.paths.global_orms_dir();
    let args = vec![
        OsString::from("run"),
        OsString::from("--silent"),
        OsString::from(script_name),
    ];
    run_npm(
        state,
        launch,
        &prefix,
        args,
        &action,
        kind,
        ORM_COMMAND_TIMEOUT,
        Some(site_path),
    )
    .await
}

async fn resolve_node(state: &AppState) -> PathBuf {
    match crate::services::resolve_runtime_binary(state, RuntimeKind::Node).await {
        Ok((program, _)) => program,
        Err(_) => PathBuf::from(if cfg!(windows) { "node.exe" } else { "node" }),
    }
}

async fn ensure_orms_dirs(state: &AppState) -> Result<(), IpcError> {
    for dir in [
        state.paths.global_orms_dir(),
        state.paths.orm_npm_cache_dir(),
    ] {
        tokio::fs::create_dir_all(&dir).await.map_err(|error| {
            IpcError::new(
                "IO_ERROR",
                format!("could not create {}: {error}", dir.display()),
            )
        })?;
    }
    Ok(())
}

/// Launch information for running npm through the managed Node runtime or system npm.
struct NpmLaunch {
    program: PathBuf,
    prefix_args: Vec<OsString>,
}

async fn npm_launch(state: &AppState) -> Result<NpmLaunch, IpcError> {
    if let Ok((node, _)) = crate::services::resolve_runtime_binary(state, RuntimeKind::Node).await {
        if let Some(npm_cli) = managed_npm_cli(&node) {
            return Ok(NpmLaunch {
                program: node,
                prefix_args: vec![npm_cli.into_os_string()],
            });
        }
    }
    system_npm_launch().ok_or_else(|| {
        IpcError::new(
            "NPM_NOT_FOUND",
            "npm is required for ORM installs; install Node.js from the App Store or make npm available on PATH.",
        )
    })
}

fn managed_npm_cli(node: &Path) -> Option<PathBuf> {
    let node_dir = node.parent()?;
    let mut candidates = vec![
        node_dir.join("npm-cli.js"),
        node_dir
            .join("node_modules")
            .join("npm")
            .join("bin")
            .join("npm-cli.js"),
        node_dir
            .join("lib")
            .join("node_modules")
            .join("npm")
            .join("bin")
            .join("npm-cli.js"),
    ];
    if let Some(root) = node_dir.parent() {
        candidates.push(
            root.join("node_modules")
                .join("npm")
                .join("bin")
                .join("npm-cli.js"),
        );
        candidates.push(
            root.join("lib")
                .join("node_modules")
                .join("npm")
                .join("bin")
                .join("npm-cli.js"),
        );
    }
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(windows)]
fn system_npm_launch() -> Option<NpmLaunch> {
    let dir = find_in_path("npm.cmd")
        .or_else(|| find_in_path("npm.exe"))?
        .parent()?
        .to_path_buf();
    let npm_cli = dir.join("node_modules/npm/bin/npm-cli.js");
    let node = if dir.join("node.exe").is_file() {
        dir.join("node.exe")
    } else {
        find_in_path("node.exe")?
    };
    if !npm_cli.is_file() {
        return None;
    }
    Some(NpmLaunch {
        program: node,
        prefix_args: vec![npm_cli.into_os_string()],
    })
}

#[cfg(not(windows))]
fn system_npm_launch() -> Option<NpmLaunch> {
    Some(NpmLaunch {
        program: find_in_path("npm")?,
        prefix_args: Vec::new(),
    })
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

#[allow(clippy::too_many_arguments)]
async fn run_npm(
    state: &AppState,
    launch: NpmLaunch,
    prefix: &Path,
    args: Vec<OsString>,
    action: &str,
    kind: OrmKind,
    timeout: Duration,
    site_path: Option<&Path>,
) -> Result<OrmCommandOutput, IpcError> {
    ensure_orms_dirs(state).await?;
    let mut command = tokio::process::Command::new(&launch.program);
    command
        .args(&launch.prefix_args)
        .args(&args)
        .current_dir(site_path.unwrap_or(prefix))
        .env("CI", "1")
        .env("NO_COLOR", "1")
        .env("npm_config_update_notifier", "false")
        .env("npm_config_fund", "false")
        .env("npm_config_audit", "false")
        .env("npm_config_cache", state.paths.orm_npm_cache_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(path) = build_path(&launch.program, site_path, prefix) {
        command.env("PATH", path);
    }

    let output = run_process(
        command,
        timeout,
        "NPM_NOT_FOUND",
        "npm is required for ORM installs; install Node.js from the App Store or make npm available on PATH.",
        format!("npm {action} timed out after {} seconds", timeout.as_secs()),
    )
    .await?;
    Ok(output_from(kind, action.to_string(), output))
}

fn global_install_args(prefix: &Path, package: &str) -> Vec<OsString> {
    vec![
        OsString::from("install"),
        OsString::from("--global"),
        OsString::from("--prefix"),
        prefix.as_os_str().to_owned(),
        OsString::from("--ignore-scripts"),
        OsString::from("--no-audit"),
        OsString::from("--no-fund"),
        OsString::from("--loglevel=error"),
        OsString::from(format!("{package}@latest")),
    ]
}

fn global_uninstall_args(prefix: &Path, package: &str) -> Vec<OsString> {
    vec![
        OsString::from("uninstall"),
        OsString::from("--global"),
        OsString::from("--prefix"),
        prefix.as_os_str().to_owned(),
        OsString::from("--ignore-scripts"),
        OsString::from("--no-audit"),
        OsString::from("--no-fund"),
        OsString::from("--loglevel=error"),
        OsString::from(package),
    ]
}

async fn run_process(
    mut command: tokio::process::Command,
    timeout: Duration,
    not_found_code: &str,
    not_found_message: &str,
    timeout_message: String,
) -> Result<std::process::Output, IpcError> {
    match tokio::time::timeout(timeout, command.output()).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
            Err(IpcError::new(not_found_code, not_found_message))
        }
        Ok(Err(error)) => Err(IpcError::new("ORM_EXEC_ERROR", error.to_string())),
        Err(_) => Err(IpcError::new("ORM_TIMEOUT", timeout_message)),
    }
}

fn output_from(kind: OrmKind, action: String, output: std::process::Output) -> OrmCommandOutput {
    OrmCommandOutput {
        kind,
        action,
        success: output.status.success(),
        exit_code: output.status.code(),
        stdout: truncate_output(&output.stdout),
        stderr: truncate_output(&output.stderr),
    }
}

fn build_path(program: &Path, site_path: Option<&Path>, prefix: &Path) -> Option<OsString> {
    let mut entries = Vec::new();
    if let Some(site) = site_path {
        entries.push(site.join("node_modules").join(".bin"));
    }
    if let Some(parent) = program.parent() {
        if !parent.as_os_str().is_empty() {
            entries.push(parent.to_path_buf());
        }
    }
    let global_bin = if cfg!(windows) {
        prefix.to_path_buf()
    } else {
        prefix.join("bin")
    };
    entries.push(global_bin);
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

    #[test]
    fn global_npm_commands_are_fixed_and_ignore_scripts() {
        let prefix = Path::new("/data/orms/global");
        let install = global_install_args(prefix, "prisma");
        assert!(install.contains(&OsString::from("--ignore-scripts")));
        assert!(install.contains(&OsString::from("prisma@latest")));
        assert!(install.contains(&prefix.as_os_str().to_owned()));
        let uninstall = global_uninstall_args(prefix, "drizzle-kit");
        assert!(uninstall.contains(&OsString::from("uninstall")));
        assert!(uninstall.contains(&OsString::from("drizzle-kit")));
        assert!(uninstall.contains(&OsString::from("--ignore-scripts")));
    }
}
