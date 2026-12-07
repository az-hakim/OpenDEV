//! Runtime manifest parsing, SHA-256 verification, and version installation manager.

use std::path::Path;

use devpanel_core::{OsKind, RuntimeKind};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use thiserror::Error;

/// Errors raised by runtime manifest or verification operations.
#[derive(Debug, Error)]
pub enum RuntimeError {
    /// Failed to parse the JSON manifest.
    #[error("invalid manifest JSON: {0}")]
    InvalidManifest(#[from] serde_json::Error),

    /// Filesystem I/O error.
    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),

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

    /// Filter artifacts matching the given OS and architecture.
    #[must_use]
    pub fn for_platform(&self, os: OsKind, arch: &str) -> Vec<&ManifestArtifact> {
        self.artifacts
            .iter()
            .filter(|a| a.os == os && a.arch == arch)
            .collect()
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
    .map_err(|e| std::io::Error::other(e.to_string()))?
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn parses_manifest_and_verifies_sha256() {
        let json = r#"{
            "schema_version": 1,
            "generated_at": "2026-12-07T00:00:00Z",
            "artifacts": [
                {
                    "kind": "node",
                    "version": "22.12.0",
                    "os": "linux",
                    "arch": "x86_64",
                    "url": "https://nodejs.org/dist/v22.12.0/node-v22.12.0-linux-x64.tar.xz",
                    "sha256": "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9",
                    "size_bytes": 11
                }
            ]
        }"#;
        let manifest = RuntimeManifest::from_json(json).expect("parse manifest");
        assert_eq!(manifest.for_platform(OsKind::Linux, "x86_64").len(), 1);
        assert_eq!(manifest.for_platform(OsKind::Windows, "x86_64").len(), 0);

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
}
