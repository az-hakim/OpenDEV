//! One-click Git clone helpers: URL validation, folder slugs, and document-root detection.

use std::path::Path;

use crate::error::CoreError;

/// Validate and normalise a Git URL accepted by the clone wizard.
///
/// Only remote forms are accepted; a leading `-` is rejected so the URL can never be
/// parsed as a `git clone` option.
pub fn validate_git_url(raw: &str) -> Result<String, CoreError> {
    let url = raw.trim();
    if url.is_empty() {
        return Err(CoreError::Validation("repository URL is empty".to_string()));
    }
    if url.len() > 2048 {
        return Err(CoreError::Validation(
            "repository URL is too long".to_string(),
        ));
    }
    if url.starts_with('-') || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(CoreError::Validation(
            "repository URL contains whitespace or starts with '-'".to_string(),
        ));
    }
    let supported = url.starts_with("https://")
        || url.starts_with("http://")
        || url.starts_with("ssh://")
        || url.starts_with("git://")
        || (url.starts_with("git@") && url.contains(':'));
    if !supported {
        return Err(CoreError::Validation(
            "use an https://, ssh://, git://, or git@host:owner/repo URL".to_string(),
        ));
    }
    Ok(url.to_string())
}

/// Turn a display name into a lowercase folder slug (`My Shop` -> `my-shop`).
#[must_use]
pub fn slugify(name: &str) -> String {
    let mut slug = String::with_capacity(name.len());
    for ch in name.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches('-').to_string()
}

/// Pick the document root of a freshly cloned project (`public` when it exists, else `.`).
#[must_use]
pub fn detect_document_root(repo_dir: &Path) -> String {
    if repo_dir.join("public").is_dir() {
        "public".to_string()
    } else {
        ".".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_remote_urls_and_rejects_argument_injection() {
        assert_eq!(
            validate_git_url(" https://github.com/acme/store.git ").expect("https url"),
            "https://github.com/acme/store.git"
        );
        assert!(validate_git_url("git@github.com:acme/store.git").is_ok());
        assert!(validate_git_url("ssh://git@example.com/acme/store.git").is_ok());
        assert!(validate_git_url("--upload-pack=evil").is_err());
        assert!(validate_git_url("https://github.com/acme/store.git --evil").is_err());
        assert!(validate_git_url("/local/path").is_err());
        assert!(validate_git_url("").is_err());
    }

    #[test]
    fn slugifies_display_names() {
        assert_eq!(slugify("My Shop"), "my-shop");
        assert_eq!(slugify("  API_v2  "), "api-v2");
        assert_eq!(slugify("!!!"), "");
    }

    #[test]
    fn detects_public_document_root() {
        let tmp = tempfile::tempdir().expect("tempdir");
        assert_eq!(detect_document_root(tmp.path()), ".");
        std::fs::create_dir(tmp.path().join("public")).expect("create public");
        assert_eq!(detect_document_root(tmp.path()), "public");
    }
}
