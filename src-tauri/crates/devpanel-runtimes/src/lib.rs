//! Runtime manifest parsing, SHA-256 verified downloads, archive extraction, and version installation.

use std::path::{Path, PathBuf};
use std::time::Duration;

use devpanel_core::{InstalledRuntime, OsKind, RuntimeKind};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use thiserror::Error;
use tokio::io::AsyncWriteExt;

/// Catalog shipped inside the binary and used when no local manifest override exists.
///
/// shortcut: the catalog is embedded instead of fetched from a hosted endpoint, upgrade once a
/// signed manifest URL is published (REQUIREMENTS.md §4).
pub const BUILTIN_MANIFEST_JSON: &str = include_str!("../manifest.json");

/// Errors raised by runtime manifest, download, or installation operations.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// Failed to parse the JSON manifest.
    #[error("invalid manifest JSON: {0}")]
    InvalidManifest(#[from] serde_json::Error),

    /// Filesystem I/O error.
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),

    /// HTTP download failed.
    #[error("download failed: {0}")]
    Http(String),

    /// Archive format is not supported by the installer.
    #[error("unsupported archive format: {0}")]
    UnsupportedArchive(String),

    /// ZIP archive could not be read.
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),

    /// A blocking extraction task failed to join.
    #[error("task join error: {0}")]
    Join(String),

    /// The requested artifact id is not present in the manifest.
    #[error("artifact not found in manifest: {0}")]
    ArtifactNotFound(String),

    /// SHA-256 checksum mismatch after download.
    #[error("checksum mismatch for {artifact}: expected {expected}, got {actual}")]
    ChecksumMismatch {
        /// Artifact identifier.
        artifact: String,
        /// Expected SHA-256 hex digest.
        expected: String,
        /// Actual computed SHA-256 hex digest.
        actual: String,
    },
}

/// Single downloadable runtime/tool artifact inside a signed/hashed manifest.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct ManifestArtifact {
    /// Runtime or tool kind.
    pub kind: RuntimeKind,
    /// Semantic version string.
    pub version: String,
    /// Target OS (`windows`, `macos`, `linux`).
    pub os: OsKind,
    /// CPU architecture (`x86_64`, `aarch64`).
    pub arch: String,
    /// Download URL (never hardcoded in application code).
    pub url: String,
    /// Expected lowercase SHA-256 hex digest.
    pub sha256: String,
    /// Archive size in bytes.
    pub size_bytes: u64,
}

impl ManifestArtifact {
    /// Stable identifier used as the installed runtime id and for progress events.
    #[must_use]
    pub fn id(&self) -> String {
        format!(
            "{}-{}-{}-{}",
            self.kind.as_str(),
            self.version,
            self.os.as_str(),
            self.arch
        )
    }
}

/// Top-level runtime catalog manifest loaded from the hosted JSON endpoint or local cache.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct RuntimeManifest {
    /// Manifest schema version.
    pub schema_version: u32,
    /// ISO-8601 generation timestamp.
    pub generated_at: String,
    /// Available artifacts.
    pub artifacts: Vec<ManifestArtifact>,
}

impl RuntimeManifest {
    /// Parse a [`RuntimeManifest`] from JSON text.
    pub fn from_json(raw: &str) -> Result<Self, RuntimeError> {
        Ok(serde_json::from_str(raw)?)
    }

    /// Parse the catalog embedded in the binary.
    pub fn builtin() -> Result<Self, RuntimeError> {
        Self::from_json(BUILTIN_MANIFEST_JSON)
    }

    /// Load a local manifest override when present, otherwise fall back to the embedded catalog.
    pub fn load_or_builtin(override_path: &Path) -> Result<Self, RuntimeError> {
        if override_path.is_file() {
            Self::from_json(&std::fs::read_to_string(override_path)?)
        } else {
            Self::builtin()
        }
    }

    /// Filter artifacts matching the given OS and architecture.
    #[must_use]
    pub fn for_platform(&self, os: OsKind, arch: &str) -> Vec<&ManifestArtifact> {
        self.artifacts
            .iter()
            .filter(|a| a.os == os && a.arch == arch)
            .collect()
    }

    /// Look up an artifact by its stable identifier.
    pub fn artifact(&self, id: &str) -> Result<&ManifestArtifact, RuntimeError> {
        self.artifacts
            .iter()
            .find(|a| a.id() == id)
            .ok_or_else(|| RuntimeError::ArtifactNotFound(id.to_string()))
    }
}

/// Compute the lowercase hex SHA-256 digest of a file on disk.
pub async fn compute_sha256(path: &Path) -> Result<String, RuntimeError> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        use std::io::Read;
        let mut file = std::fs::File::open(&path)?;
        let mut hasher = Sha256::new();
        let mut buf = [0_u8; 65_536];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(|e| RuntimeError::Join(e.to_string()))?
}

/// Verify that `path` matches `expected_sha256` (case-insensitive hex).
pub async fn verify_sha256(
    artifact_name: &str,
    path: &Path,
    expected_sha256: &str,
) -> Result<(), RuntimeError> {
    let actual = compute_sha256(path).await?;
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if actual != expected {
        return Err(RuntimeError::ChecksumMismatch {
            artifact: artifact_name.to_string(),
            expected,
            actual,
        });
    }
    Ok(())
}

/// Download, verify, and unpack `artifact` into `<runtimes_root>/<kind>/<version>`.
///
/// `on_progress` receives `(downloaded_bytes, total_bytes)` while the archive streams to disk.
pub async fn install_artifact<F>(
    runtimes_root: &Path,
    artifact: &ManifestArtifact,
    on_progress: F,
) -> Result<InstalledRuntime, RuntimeError>
where
    F: Fn(u64, u64),
{
    let id = artifact.id();
    let downloads = runtimes_root.join(".downloads");
    let staging_root = runtimes_root.join(".staging");
    tokio::fs::create_dir_all(&downloads).await?;
    let archive_path = downloads.join(&id);

    let result = install_inner(runtimes_root, artifact, &archive_path, &on_progress).await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&archive_path).await;
        let _ = tokio::fs::remove_dir_all(staging_root.join(&id)).await;
    }
    result
}

async fn install_inner<F>(
    runtimes_root: &Path,
    artifact: &ManifestArtifact,
    archive_path: &Path,
    on_progress: &F,
) -> Result<InstalledRuntime, RuntimeError>
where
    F: Fn(u64, u64),
{
    download_verified(artifact, archive_path, on_progress).await?;

    let kind_dir = runtimes_root.join(artifact.kind.as_str());
    let final_dir = kind_dir.join(&artifact.version);
    let staging_dir = runtimes_root.join(".staging").join(artifact.id());
    let backup_dir = kind_dir.join(format!(".{}.old", artifact.id()));
    tokio::fs::create_dir_all(&kind_dir).await?;

    let archive = archive_path.to_path_buf();
    let url = artifact.url.clone();
    let staging = staging_dir.clone();
    let dest = final_dir.clone();
    let backup = backup_dir.clone();
    let kind = artifact.kind;
    let extraction = tokio::task::spawn_blocking(move || -> Result<(), RuntimeError> {
        if staging.exists() {
            std::fs::remove_dir_all(&staging)?;
        }
        std::fs::create_dir_all(&staging)?;
        // Extract fully before touching an existing install so a failed unpack keeps it intact.
        extract_archive(&archive, &url, &staging)?;

        if backup.exists() {
            std::fs::remove_dir_all(&backup)?;
        }
        let had_previous = dest.exists();
        if had_previous {
            std::fs::rename(&dest, &backup)?;
        }
        let result =
            flatten_single_root(&staging, &dest).and_then(|()| ensure_bunx_alias(kind, &dest));
        match result {
            Ok(()) => {
                if had_previous {
                    let _ = std::fs::remove_dir_all(&backup);
                }
                Ok(())
            }
            Err(error) => {
                let _ = std::fs::remove_dir_all(&dest);
                if had_previous {
                    let _ = std::fs::rename(&backup, &dest);
                }
                let _ = std::fs::remove_dir_all(&staging);
                Err(error)
            }
        }
    })
    .await
    .map_err(|e| RuntimeError::Join(e.to_string()))?;

    let _ = tokio::fs::remove_file(archive_path).await;
    let _ = tokio::fs::remove_dir_all(&staging_dir).await;
    extraction?;

    Ok(InstalledRuntime {
        id: artifact.id(),
        kind: artifact.kind,
        version: artifact.version.clone(),
        install_path: final_dir.to_string_lossy().to_string(),
        sha256: artifact.sha256.to_ascii_lowercase(),
        is_default: false,
        installed_at: chrono::Utc::now().to_rfc3339(),
    })
}

/// Longest pause allowed between two chunks while downloading an archive.
const DOWNLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(60);
/// Fallback download cap when a manifest entry does not declare its size.
const FALLBACK_DOWNLOAD_CAP_BYTES: u64 = 512 * 1024 * 1024;

async fn download_verified<F>(
    artifact: &ManifestArtifact,
    dest: &Path,
    on_progress: &F,
) -> Result<(), RuntimeError>
where
    F: Fn(u64, u64),
{
    let client = Client::builder()
        .user_agent(concat!("OpenDEV/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| RuntimeError::Http(e.to_string()))?;

    let mut response = client
        .get(&artifact.url)
        .send()
        .await
        .map_err(|e| RuntimeError::Http(e.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(RuntimeError::Http(format!(
            "{} returned HTTP {status}",
            artifact.url
        )));
    }

    let cap = if artifact.size_bytes > 0 {
        artifact.size_bytes
    } else {
        FALLBACK_DOWNLOAD_CAP_BYTES
    };
    if response.content_length().is_some_and(|len| len > cap) {
        return Err(RuntimeError::Http(format!(
            "{} is larger than the expected {cap} bytes",
            artifact.url
        )));
    }

    let total = response.content_length().unwrap_or(artifact.size_bytes);
    let mut file = tokio::fs::File::create(dest).await?;
    let mut hasher = Sha256::new();
    let mut downloaded = 0_u64;
    on_progress(0, total);
    loop {
        let next = tokio::time::timeout(DOWNLOAD_IDLE_TIMEOUT, response.chunk())
            .await
            .map_err(|_| RuntimeError::Http(format!("{} timed out", artifact.url)))?
            .map_err(|e| RuntimeError::Http(e.to_string()))?;
        let Some(chunk) = next else {
            break;
        };
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > cap {
            drop(file);
            let _ = tokio::fs::remove_file(dest).await;
            return Err(RuntimeError::Http(format!(
                "{} exceeded the expected {cap} bytes",
                artifact.url
            )));
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        on_progress(downloaded, total);
    }
    file.flush().await?;
    drop(file);

    let actual = hex::encode(hasher.finalize());
    let expected = artifact.sha256.trim().to_ascii_lowercase();
    if actual != expected {
        let _ = tokio::fs::remove_file(dest).await;
        return Err(RuntimeError::ChecksumMismatch {
            artifact: artifact.id(),
            expected,
            actual,
        });
    }
    Ok(())
}

/// Extract an archive into `dest`, choosing the format from the download URL suffix.
fn extract_archive(archive_path: &Path, url: &str, dest: &Path) -> Result<(), RuntimeError> {
    if url.ends_with(".zip") {
        let file = std::fs::File::open(archive_path)?;
        extract_zip(file, dest)
    } else if url.ends_with(".tar.gz") || url.ends_with(".tgz") {
        let file = std::fs::File::open(archive_path)?;
        extract_tar_gz(file, dest)
    } else if url.ends_with(".phar") {
        let name = url.rsplit('/').next().unwrap_or("tool.phar");
        std::fs::copy(archive_path, dest.join(name))?;
        Ok(())
    } else {
        Err(RuntimeError::UnsupportedArchive(url.to_string()))
    }
}

fn extract_tar_gz(file: std::fs::File, dest: &Path) -> Result<(), RuntimeError> {
    let decoder = flate2::read::GzDecoder::new(file);
    tar::Archive::new(decoder).unpack(dest)?;
    Ok(())
}

fn extract_zip(file: std::fs::File, dest: &Path) -> Result<(), RuntimeError> {
    let mut zip = zip::ZipArchive::new(file)?;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        // `enclosed_name` is None for absolute paths and `..` traversal, which are skipped.
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let out_path = dest.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path)?;
            continue;
        }
        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out)?;
        #[cfg(unix)]
        if let Some(mode) = entry.unix_mode() {
            use std::os::unix::fs::PermissionsExt;
            let permissions = mode & 0o777;
            if permissions != 0 {
                std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(permissions))?;
            }
        }
    }
    Ok(())
}

/// Move the staging directory to `dest`, dropping a single wrapping folder when the archive has one.
fn flatten_single_root(staging: &Path, dest: &Path) -> Result<(), RuntimeError> {
    let mut entries = std::fs::read_dir(staging)?;
    let first = entries.next().transpose()?;
    let second = entries.next().transpose()?;
    match (first, second) {
        (None, _) => Err(RuntimeError::UnsupportedArchive(
            "archive contains no files".to_string(),
        )),
        (Some(entry), None) if entry.file_type()?.is_dir() => {
            std::fs::rename(entry.path(), dest)?;
            std::fs::remove_dir(staging)?;
            Ok(())
        }
        _ => {
            std::fs::rename(staging, dest)?;
            Ok(())
        }
    }
}

/// Path of the `bunx` alias in an installed Bun runtime directory.
#[must_use]
pub fn bunx_path(install_path: &Path) -> PathBuf {
    install_path.join(if cfg!(windows) { "bunx.exe" } else { "bunx" })
}

/// Add Bun's `bunx` command alias next to the installed `bun` binary.
fn ensure_bunx_alias(kind: RuntimeKind, install_path: &Path) -> Result<(), RuntimeError> {
    if kind != RuntimeKind::Bun {
        return Ok(());
    }
    let bun = binary_path(RuntimeKind::Bun, install_path);
    let bunx = bunx_path(install_path);
    if bunx.exists() {
        return Ok(());
    }
    if std::fs::hard_link(&bun, &bunx).is_err() {
        std::fs::copy(&bun, &bunx)?;
    }
    Ok(())
}

/// Absolute path of the primary binary for an installed runtime directory.
#[must_use]
pub fn binary_path(kind: RuntimeKind, install_path: &Path) -> PathBuf {
    match kind {
        RuntimeKind::Node => {
            install_path
                .join("bin")
                .join(if cfg!(windows) { "node.exe" } else { "node" })
        }
        RuntimeKind::Php => install_path.join(if cfg!(windows) { "php.exe" } else { "php" }),
        RuntimeKind::Caddy => install_path.join(if cfg!(windows) { "caddy.exe" } else { "caddy" }),
        RuntimeKind::Composer => install_path.join("composer.phar"),
        RuntimeKind::Pnpm => install_path.join(if cfg!(windows) { "pnpm.exe" } else { "pnpm" }),
        RuntimeKind::Bun => install_path.join(if cfg!(windows) { "bun.exe" } else { "bun" }),
        RuntimeKind::Yarn => install_path.join("bin").join("yarn.js"),
        RuntimeKind::Deno => install_path.join(if cfg!(windows) { "deno.exe" } else { "deno" }),
        _ => install_path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn manifest_json() -> &'static str {
        r#"{
            "schema_version": 1,
            "generated_at": "2026-12-07T00:00:00Z",
            "artifacts": [
                {
                    "kind": "node",
                    "version": "22.12.0",
                    "os": "linux",
                    "arch": "x86_64",
                    "url": "https://nodejs.org/dist/v22.12.0/node-v22.12.0-linux-x64.tar.gz",
                    "sha256": "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9",
                    "size_bytes": 11
                }
            ]
        }"#
    }

    #[tokio::test]
    async fn parses_manifest_and_verifies_sha256() {
        let manifest = RuntimeManifest::from_json(manifest_json()).expect("parse manifest");
        assert_eq!(manifest.for_platform(OsKind::Linux, "x86_64").len(), 1);
        assert_eq!(manifest.for_platform(OsKind::Windows, "x86_64").len(), 0);
        let artifact = manifest
            .artifact("node-22.12.0-linux-x86_64")
            .expect("lookup artifact by id");
        assert_eq!(artifact.version, "22.12.0");

        let tmp = tempfile::NamedTempFile::new().expect("temp file");
        std::fs::write(tmp.path(), b"hello world").expect("write");

        verify_sha256(
            "node-22.12.0",
            tmp.path(),
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9",
        )
        .await
        .expect("checksum should pass");

        let err = verify_sha256("node-22.12.0", tmp.path(), "0000")
            .await
            .expect_err("checksum should fail");
        assert!(matches!(err, RuntimeError::ChecksumMismatch { .. }));
    }

    #[test]
    fn builtin_manifest_covers_php_and_node_on_every_target_os() {
        let manifest = RuntimeManifest::builtin().expect("embedded manifest parses");
        for kind in [
            RuntimeKind::Php,
            RuntimeKind::Node,
            RuntimeKind::Caddy,
            RuntimeKind::Composer,
            RuntimeKind::Pnpm,
            RuntimeKind::Bun,
            RuntimeKind::Yarn,
            RuntimeKind::Deno,
        ] {
            for os in [OsKind::Windows, OsKind::MacOs, OsKind::Linux] {
                assert!(
                    manifest
                        .artifacts
                        .iter()
                        .any(|a| a.kind == kind && a.os == os && a.arch == "x86_64"),
                    "missing {kind:?} x86_64 artifact for {os:?}"
                );
            }
        }
        for kind in [
            RuntimeKind::Pnpm,
            RuntimeKind::Bun,
            RuntimeKind::Yarn,
            RuntimeKind::Deno,
        ] {
            for os in [OsKind::MacOs, OsKind::Linux] {
                assert!(
                    manifest
                        .artifacts
                        .iter()
                        .any(|a| a.kind == kind && a.os == os && a.arch == "aarch64"),
                    "missing {kind:?} aarch64 artifact for {os:?}"
                );
            }
        }
        for artifact in &manifest.artifacts {
            assert_eq!(
                artifact.sha256.len(),
                64,
                "{} has a bad digest",
                artifact.id()
            );
            assert!(artifact.url.starts_with("https://"));
        }
    }

    #[test]
    fn resolves_primary_binaries() {
        let root = Path::new("/runtimes");
        assert_eq!(
            binary_path(RuntimeKind::Caddy, root)
                .file_name()
                .and_then(|n| n.to_str()),
            Some(if cfg!(windows) { "caddy.exe" } else { "caddy" })
        );
        assert_eq!(
            binary_path(RuntimeKind::Php, root)
                .file_name()
                .and_then(|n| n.to_str()),
            Some(if cfg!(windows) { "php.exe" } else { "php" })
        );
        assert_eq!(
            binary_path(RuntimeKind::Pnpm, root)
                .file_name()
                .and_then(|n| n.to_str()),
            Some(if cfg!(windows) { "pnpm.exe" } else { "pnpm" })
        );
        assert_eq!(
            binary_path(RuntimeKind::Bun, root)
                .file_name()
                .and_then(|n| n.to_str()),
            Some(if cfg!(windows) { "bun.exe" } else { "bun" })
        );
        assert_eq!(
            binary_path(RuntimeKind::Composer, root)
                .file_name()
                .and_then(|n| n.to_str()),
            Some("composer.phar")
        );
        assert_eq!(
            binary_path(RuntimeKind::Deno, root)
                .file_name()
                .and_then(|n| n.to_str()),
            Some(if cfg!(windows) { "deno.exe" } else { "deno" })
        );
        assert_eq!(
            binary_path(RuntimeKind::Yarn, root),
            root.join("bin").join("yarn.js")
        );
        assert_eq!(
            bunx_path(root).file_name().and_then(|n| n.to_str()),
            Some(if cfg!(windows) { "bunx.exe" } else { "bunx" })
        );
    }

    #[test]
    fn creates_bunx_alias_when_bun_is_installed() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let install = tmp.path().join("1.4.5");
        std::fs::create_dir_all(&install).expect("install dir");
        let bun = binary_path(RuntimeKind::Bun, &install);
        std::fs::write(&bun, b"bun-binary").expect("write bun");

        ensure_bunx_alias(RuntimeKind::Bun, &install).expect("create alias");

        let bunx = bunx_path(&install);
        assert_eq!(std::fs::read(&bunx).expect("read bunx"), b"bun-binary");
    }

    #[test]
    fn extracts_tar_gz_and_strips_single_root_folder() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let archive_path = tmp.path().join("node.tar.gz");
        {
            let file = std::fs::File::create(&archive_path).expect("create archive");
            let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
            let mut builder = tar::Builder::new(encoder);
            let body = b"#!/bin/sh\necho node\n";
            let mut header = tar::Header::new_gnu();
            header.set_size(body.len() as u64);
            header.set_mode(0o755);
            header.set_cksum();
            builder
                .append_data(&mut header, "node-v22.23.5/bin/node", &body[..])
                .expect("append file");
            builder
                .into_inner()
                .expect("finish tar")
                .finish()
                .expect("finish gz");
        }

        let staging = tmp.path().join("staging");
        let dest = tmp.path().join("install");
        std::fs::create_dir_all(&staging).expect("staging");
        let file = std::fs::File::open(&archive_path).expect("open archive");
        extract_tar_gz(file, &staging).expect("extract tar.gz");
        flatten_single_root(&staging, &dest).expect("flatten");

        let binary = dest.join("bin").join("node");
        assert!(binary.is_file(), "expected {binary:?} to exist");
        assert_eq!(
            std::fs::read_to_string(binary).expect("read binary"),
            "#!/bin/sh\necho node\n"
        );
    }

    #[test]
    fn installs_raw_phar_downloads() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let source = tmp.path().join("composer.phar");
        std::fs::write(&source, b"phar-bytes").expect("write phar");
        let dest = tmp.path().join("staging");
        std::fs::create_dir_all(&dest).expect("staging");
        extract_archive(&source, "https://example.test/2.11.4/composer.phar", &dest)
            .expect("extract phar");
        assert_eq!(
            std::fs::read(dest.join("composer.phar")).expect("read phar"),
            b"phar-bytes"
        );
    }

    #[cfg(unix)]
    #[test]
    fn extracts_zip_preserving_executable_bits() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().expect("tempdir");
        let archive_path = tmp.path().join("tool.zip");
        {
            let file = std::fs::File::create(&archive_path).expect("create archive");
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
            writer.start_file("bun", options).expect("start file");
            writer.write_all(b"#!/bin/sh\n").expect("write file");
            writer.finish().expect("finish");
        }
        let dest = tmp.path().join("staging");
        std::fs::create_dir_all(&dest).expect("staging");
        let file = std::fs::File::open(&archive_path).expect("open archive");
        extract_zip(file, &dest).expect("extract zip");
        let mode = std::fs::metadata(dest.join("bun"))
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o755);
    }

    #[test]
    fn extracts_zip_keeping_root_level_files() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let archive_path = tmp.path().join("php.zip");
        {
            let file = std::fs::File::create(&archive_path).expect("create archive");
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            writer.start_file("php.exe", options).expect("start file");
            writer.write_all(b"php-binary").expect("write file");
            writer
                .start_file("ext/php_curl.dll", options)
                .expect("start nested");
            writer.write_all(b"dll").expect("write nested");
            writer.finish().expect("finish zip");
        }

        let staging = tmp.path().join("staging");
        let dest = tmp.path().join("install");
        std::fs::create_dir_all(&staging).expect("staging");
        let file = std::fs::File::open(&archive_path).expect("open archive");
        extract_zip(file, &staging).expect("extract zip");
        flatten_single_root(&staging, &dest).expect("flatten");

        assert_eq!(
            std::fs::read_to_string(dest.join("php.exe")).expect("read php.exe"),
            "php-binary"
        );
        assert!(dest.join("ext").join("php_curl.dll").is_file());
    }

    #[test]
    fn zip_extraction_skips_path_traversal_entries() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let archive_path = tmp.path().join("evil.zip");
        {
            let file = std::fs::File::create(&archive_path).expect("create archive");
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            writer
                .start_file("../escape.txt", options)
                .expect("start file");
            writer.write_all(b"escaped").expect("write file");
            writer.finish().expect("finish zip");
        }

        let staging = tmp.path().join("staging");
        std::fs::create_dir_all(&staging).expect("staging");
        let file = std::fs::File::open(&archive_path).expect("open archive");
        extract_zip(file, &staging).expect("extract zip");

        assert!(
            !tmp.path().join("escape.txt").exists(),
            "entry escaped the destination directory"
        );
    }

    #[tokio::test]
    async fn download_larger_than_manifest_size_is_rejected() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("server addr");
        let body = b"hello world".to_vec();
        let digest = hex::encode(Sha256::digest(&body));
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept request");
            let mut buffer = [0_u8; 1024];
            let _ = socket.read(&mut buffer).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(&body).await;
        });

        let tmp = tempfile::tempdir().expect("tempdir");
        let dest = tmp.path().join("archive.zip");
        let artifact = ManifestArtifact {
            kind: RuntimeKind::Caddy,
            version: "2.11.9".to_string(),
            os: OsKind::Linux,
            arch: "x86_64".to_string(),
            url: format!("http://{addr}/caddy.zip"),
            sha256: digest,
            size_bytes: 4,
        };
        download_verified(&artifact, &dest, &|_, _| {})
            .await
            .expect_err("oversized download must fail");
        assert!(!dest.exists(), "partial download must be removed");
    }

    #[tokio::test]
    async fn failed_reinstall_keeps_the_existing_install() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test server");
        let addr = listener.local_addr().expect("server addr");
        let bad_archive = b"not a real zip".to_vec();
        let digest = hex::encode(Sha256::digest(&bad_archive));
        let served = bad_archive.clone();
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept request");
            let mut buffer = [0_u8; 1024];
            let _ = socket.read(&mut buffer).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                served.len()
            );
            let _ = socket.write_all(head.as_bytes()).await;
            let _ = socket.write_all(&served).await;
        });

        let tmp = tempfile::tempdir().expect("tempdir");
        let existing = tmp.path().join("caddy").join("2.11.9");
        std::fs::create_dir_all(&existing).expect("existing install");
        std::fs::write(existing.join("caddy"), "old-binary").expect("write marker");
        let artifact = ManifestArtifact {
            kind: RuntimeKind::Caddy,
            version: "2.11.9".to_string(),
            os: OsKind::Linux,
            arch: "x86_64".to_string(),
            url: format!("http://{addr}/caddy.zip"),
            sha256: digest,
            size_bytes: bad_archive.len() as u64,
        };

        install_artifact(tmp.path(), &artifact, |_, _| {})
            .await
            .expect_err("corrupt archive must fail");
        assert_eq!(
            std::fs::read_to_string(existing.join("caddy")).expect("old install survives"),
            "old-binary"
        );
        assert!(!tmp
            .path()
            .join("caddy")
            .join(".caddy-2.11.9-linux-x86_64.old")
            .exists());
    }

    #[test]
    fn flatten_rejects_empty_archive() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let staging = tmp.path().join("staging");
        std::fs::create_dir_all(&staging).expect("staging");
        let err = flatten_single_root(&staging, &tmp.path().join("install"))
            .expect_err("empty archive must fail");
        assert!(matches!(err, RuntimeError::UnsupportedArchive(_)));
    }
}
