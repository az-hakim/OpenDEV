use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::error::CoreError;

/// Resolved application directory layout using OS-native locations.
#[derive(Debug, Clone)]
pub struct AppPaths {
    data_dir: PathBuf,
    config_dir: PathBuf,
}

impl AppPaths {
    /// Resolve standard OS-native directories via `directories::ProjectDirs`.
    ///
    /// - Windows: `%APPDATA%\OpenDEV\OpenDEV`
    /// - macOS: `~/Library/Application Support/dev.OpenDEV.OpenDEV`
    /// - Linux: `~/.local/share/opendev`
    pub fn resolve() -> Result<Self, CoreError> {
        let proj = ProjectDirs::from("dev", "OpenDEV", "OpenDEV")
            .ok_or(CoreError::DirectoriesUnavailable)?;
        Ok(Self {
            data_dir: proj.data_local_dir().to_path_buf(),
            config_dir: proj.config_dir().to_path_buf(),
        })
    }

    /// Construct [`AppPaths`] rooted at a custom directory (intended for tests).
    #[must_use]
    pub fn from_root(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref().to_path_buf();
        Self {
            data_dir: root.join("data"),
            config_dir: root.join("config"),
        }
    }

    /// Ensure all core subdirectories exist on disk.
    pub fn ensure_dirs(&self) -> Result<(), CoreError> {
        for dir in [
            self.data_dir(),
            self.config_dir(),
            &self.logs_dir(),
            &self.runtimes_dir(),
            &self.certs_dir(),
            &self.sites_dir(),
            &self.projects_dir(),
            &self.backups_dir(),
            &self.orms_dir(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// Root local data directory.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Root configuration directory.
    #[must_use]
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    /// Directory where managed service and site logs are written.
    #[must_use]
    pub fn logs_dir(&self) -> PathBuf {
        self.data_dir.join("logs")
    }

    /// Directory where downloaded PHP, Node.js, and service binaries live.
    #[must_use]
    pub fn runtimes_dir(&self) -> PathBuf {
        self.data_dir.join("runtimes")
    }

    /// Directory for the local root CA and generated site certificates.
    #[must_use]
    pub fn certs_dir(&self) -> PathBuf {
        self.data_dir.join("certs")
    }

    /// Directory for generated virtual-host / Caddy configuration files.
    #[must_use]
    pub fn sites_dir(&self) -> PathBuf {
        self.config_dir.join("sites")
    }

    /// Directory for per-site and database backups.
    #[must_use]
    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir.join("backups")
    }

    /// Directory for managed global ORM CLI installs and their npm cache.
    #[must_use]
    pub fn orms_dir(&self) -> PathBuf {
        self.data_dir.join("orms")
    }

    /// npm prefix for globally installed ORM CLIs.
    #[must_use]
    pub fn global_orms_dir(&self) -> PathBuf {
        self.orms_dir().join("global")
    }

    /// npm cache kept inside OpenDEV's ORM tooling directory.
    #[must_use]
    pub fn orm_npm_cache_dir(&self) -> PathBuf {
        self.orms_dir().join("npm-cache")
    }

    /// Directory where cloned Git projects are checked out.
    #[must_use]
    pub fn projects_dir(&self) -> PathBuf {
        self.data_dir.join("projects")
    }

    /// Path to the application SQLite database.
    #[must_use]
    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("opendev.sqlite")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_root_creates_all_expected_subdirectories() {
        let tmp = tempfile::tempdir().expect("create temp dir");
        let paths = AppPaths::from_root(tmp.path());
        paths.ensure_dirs().expect("ensure dirs");

        assert!(paths.data_dir().exists());
        assert!(paths.config_dir().exists());
        assert!(paths.logs_dir().exists());
        assert!(paths.runtimes_dir().exists());
        assert!(paths.certs_dir().exists());
        assert!(paths.sites_dir().exists());
        assert!(paths.projects_dir().exists());
        assert!(paths.backups_dir().exists());
        assert!(paths.orms_dir().exists());
        assert_eq!(
            paths.db_path(),
            tmp.path().join("data").join("opendev.sqlite")
        );
    }
}
