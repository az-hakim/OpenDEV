//! Site folder snapshots: zip a project before risky changes and restore it later.
//!
//! Heavy dependency folders (`node_modules`, `vendor`, `.git`) are skipped so a snapshot
//! stays small; reinstall dependencies after restoring.

use std::fs::File;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::error::CoreError;

/// Directory names skipped when taking a snapshot.
pub const SNAPSHOT_SKIP_DIRS: [&str; 3] = ["node_modules", "vendor", ".git"];

/// Maximum number of files in one snapshot.
pub const SNAPSHOT_MAX_FILES: u64 = 50_000;

/// Maximum uncompressed bytes in one snapshot (512 MiB).
pub const SNAPSHOT_MAX_BYTES: u64 = 512 * 1024 * 1024;

/// What a snapshot contains.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct SnapshotSummary {
    /// Files written or restored.
    pub files: u64,
    /// Uncompressed bytes.
    pub bytes: u64,
}

/// Generate a unique snapshot id.
#[must_use]
pub fn new_snapshot_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Zip `site_dir` into `zip_path`, skipping dependency folders and symlinks.
pub fn create_site_zip(site_dir: &Path, zip_path: &Path) -> Result<SnapshotSummary, CoreError> {
    if !site_dir.is_dir() {
        return Err(CoreError::Validation(format!(
            "{} is not a directory",
            site_dir.display()
        )));
    }
    let file = File::create(zip_path)?;
    let result = write_site_zip(site_dir, file);
    if result.is_err() {
        let _ = std::fs::remove_file(zip_path);
    }
    result
}

fn write_site_zip(site_dir: &Path, file: File) -> Result<SnapshotSummary, CoreError> {
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut summary = SnapshotSummary {
        files: 0,
        bytes: 0,
    };
    let mut stack = vec![site_dir.to_path_buf()];

    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                let skip = entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| SNAPSHOT_SKIP_DIRS.contains(&name));
                if !skip {
                    stack.push(path);
                }
                continue;
            }
            if !file_type.is_file() {
                continue;
            }

            summary.files += 1;
            summary.bytes += entry.metadata()?.len();
            if summary.files > SNAPSHOT_MAX_FILES || summary.bytes > SNAPSHOT_MAX_BYTES {
                return Err(CoreError::Validation(
                    "site is too large to snapshot (limit 50,000 files / 512 MiB after skipping node_modules, vendor and .git)".to_string(),
                ));
            }

            let relative = path
                .strip_prefix(site_dir)
                .map_err(|_| CoreError::Validation("path escaped the site folder".to_string()))?;
            let name = relative.to_string_lossy().replace('\\', "/");
            writer
                .start_file(name, options)
                .map_err(|e| CoreError::Validation(e.to_string()))?;
            let mut source = File::open(&path)?;
            std::io::copy(&mut source, &mut writer)?;
        }
    }

    writer
        .finish()
        .map_err(|e| CoreError::Validation(e.to_string()))?;
    Ok(summary)
}

/// Extract a snapshot back into `site_dir`, overwriting files that changed since.
pub fn restore_site_zip(zip_path: &Path, site_dir: &Path) -> Result<SnapshotSummary, CoreError> {
    std::fs::create_dir_all(site_dir)?;
    let file = File::open(zip_path)?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| CoreError::Validation(e.to_string()))?;
    let mut summary = SnapshotSummary {
        files: 0,
        bytes: 0,
    };

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| CoreError::Validation(e.to_string()))?;
        // `enclosed_name` is None for absolute paths and `..`, so traversal is skipped.
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let destination: PathBuf = site_dir.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&destination)?;
            continue;
        }
        if let Some(parent) = destination.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut target = File::create(&destination)?;
        std::io::copy(&mut entry, &mut target)?;
        summary.files += 1;
        summary.bytes += entry.size();
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zips_site_skipping_dependency_folders_and_restores_it() {
        let source = tempfile::tempdir().expect("source");
        std::fs::create_dir_all(source.path().join("app")).expect("app dir");
        std::fs::write(source.path().join("index.php"), "<?php echo 'hi';").expect("write index");
        std::fs::write(source.path().join("app/routes.php"), "<?php return [];").expect("write routes");
        std::fs::create_dir_all(source.path().join("node_modules/pkg")).expect("node_modules");
        std::fs::write(source.path().join("node_modules/pkg/index.js"), "x").expect("write dep");
        std::fs::create_dir_all(source.path().join("vendor")).expect("vendor");
        std::fs::write(source.path().join("vendor/autoload.php"), "x").expect("write vendor");

        let zip_dir = tempfile::tempdir().expect("zip dir");
        let zip_path = zip_dir.path().join("site.zip");
        let summary = create_site_zip(source.path(), &zip_path).expect("create snapshot");
        assert_eq!(summary.files, 2, "dependency folders are skipped");
        assert!(zip_path.exists());

        let restored = tempfile::tempdir().expect("restore");
        let restored_summary = restore_site_zip(&zip_path, restored.path()).expect("restore");
        assert_eq!(restored_summary.files, 2);
        assert_eq!(
            std::fs::read_to_string(restored.path().join("app/routes.php")).expect("read"),
            "<?php return [];"
        );
        assert!(!restored.path().join("node_modules").exists());

    }
}
