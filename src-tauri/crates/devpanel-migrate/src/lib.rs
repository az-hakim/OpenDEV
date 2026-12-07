//! Migration Assistant for discovering and importing projects from Herd, XAMPP, Laragon, and WAMP.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;
use thiserror::Error;

/// Migration Assistant errors.
#[derive(Debug, Error)]
pub enum MigrateError {
    /// Filesystem I/O error during discovery or copy.
    #[error("migration I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Legacy local development stack supported by the Migration Assistant.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LegacyStack {
    /// Laravel Herd.
    Herd,
    /// XAMPP.
    Xampp,
    /// Laragon.
    Laragon,
    /// WampServer.
    Wamp,
}

/// Discovered project candidate ready for copy-by-default migration.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct DiscoveredProject {
    /// Project directory name.
    pub name: String,
    /// Source directory path (never deleted).
    pub source_path: String,
    /// Source stack.
    pub stack: LegacyStack,
    /// Suggested local `.test` domain.
    pub suggested_domain: String,
}

/// Scan a web-root directory (e.g. `C:\laragon\www` or `/opt/lampp/htdocs`) for project folders.
pub fn scan_projects_dir(
    web_root: &Path,
    stack: LegacyStack,
) -> Result<Vec<DiscoveredProject>, MigrateError> {
    if !web_root.exists() || !web_root.is_dir() {
        return Ok(Vec::new());
    }

    let mut found = Vec::new();
    for entry in std::fs::read_dir(web_root)? {
        let entry = entry?;
        let path: PathBuf = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        let slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        found.push(DiscoveredProject {
            name: name.to_string(),
            source_path: path.to_string_lossy().to_string(),
            stack,
            suggested_domain: format!("{slug}.test"),
        });
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_projects_without_modifying_source() {
        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir(tmp.path().join("shop_app")).expect("mkdir");
        std::fs::create_dir(tmp.path().join(".hidden")).expect("mkdir");

        let projects = scan_projects_dir(tmp.path(), LegacyStack::Laragon).expect("scan");
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "shop_app");
        assert_eq!(projects[0].suggested_domain, "shop-app.test");
    }
}
