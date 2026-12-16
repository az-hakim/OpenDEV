use std::fmt::Write as _;
use std::path::Path;

use crate::error::CoreError;

/// A single line in a `.env` file, preserving formatting and comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvLine {
    /// Empty or whitespace-only line.
    Blank(String),
    /// Comment line starting with `#`.
    Comment(String),
    /// `KEY=VALUE` entry.
    Pair {
        /// Environment variable name.
        key: String,
        /// Raw or unquoted value.
        value: String,
        /// Whether the value is quoted when rendered.
        quoted: bool,
        /// Whether the line starts with `export `.
        exported: bool,
    },
}

/// Merge variables into existing `.env` content, removing entries the caller dropped.
///
/// Comments, blank lines, and surviving variables keep their position.
#[must_use]
pub fn merge_env_file(existing: &str, variables: &[(String, String)]) -> String {
    let mut env = EnvFile::parse(existing);
    let stale: Vec<String> = env
        .pairs()
        .into_iter()
        .map(|(key, _)| key.to_string())
        .filter(|key| !variables.iter().any(|(candidate, _)| candidate == key))
        .collect();
    for key in stale {
        env.remove(&key);
    }
    for (key, value) in variables {
        env.set(key.clone(), value.clone());
    }
    env.render()
}

/// Check a variable name against the dotenv/POSIX convention.
#[must_use]
pub fn is_valid_env_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Check a value: single-line, no NUL, within a sane size.
#[must_use]
pub fn is_valid_env_value(value: &str) -> bool {
    value.len() <= 8192 && !value.contains(['\n', '\r', '\0'])
}

fn unescape_double_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Comment-preserving `.env` representation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvFile {
    lines: Vec<EnvLine>,
}

impl EnvFile {
    /// Parse `.env` text while preserving comments, blank lines, and key ordering.
    #[must_use]
    pub fn parse(input: &str) -> Self {
        let mut lines = Vec::new();
        for raw in input.lines() {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                lines.push(EnvLine::Blank(raw.to_string()));
                continue;
            }
            if trimmed.starts_with('#') {
                lines.push(EnvLine::Comment(raw.to_string()));
                continue;
            }
            if let Some((left, right)) = raw.split_once('=') {
                let left_trimmed = left.trim();
                let (exported, key) = match left_trimmed.strip_prefix("export") {
                    Some(rest) if rest.chars().next().is_some_and(char::is_whitespace) => {
                        (true, rest.trim())
                    }
                    _ => (false, left_trimmed),
                };
                let right_trimmed = right.trim();
                let (value, quoted) = if right_trimmed.starts_with('"')
                    && right_trimmed.ends_with('"')
                    && right_trimmed.len() >= 2
                {
                    (
                        unescape_double_quoted(&right_trimmed[1..right_trimmed.len() - 1]),
                        true,
                    )
                } else if right_trimmed.starts_with('\'')
                    && right_trimmed.ends_with('\'')
                    && right_trimmed.len() >= 2
                {
                    (right_trimmed[1..right_trimmed.len() - 1].to_string(), true)
                } else {
                    (right_trimmed.to_string(), false)
                };
                if !key.is_empty() {
                    lines.push(EnvLine::Pair {
                        key: key.to_string(),
                        value,
                        quoted,
                        exported,
                    });
                    continue;
                }
            }
            lines.push(EnvLine::Comment(format!("# {raw}")));
        }
        Self { lines }
    }

    /// Look up a variable value by key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().find_map(|line| match line {
            EnvLine::Pair { key: k, value, .. } if k == key => Some(value.as_str()),
            _ => None,
        })
    }

    /// Update an existing key in-place or append a new key at the end.
    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        let needs_quotes = value.is_empty()
            || value
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '#' | '"' | '\'' | '\\'));

        for line in &mut self.lines {
            if let EnvLine::Pair {
                key: existing,
                value: existing_val,
                quoted,
                ..
            } = line
            {
                if existing == &key {
                    *existing_val = value;
                    *quoted = *quoted || needs_quotes;
                    return;
                }
            }
        }

        self.lines.push(EnvLine::Pair {
            key,
            value,
            quoted: needs_quotes,
            exported: false,
        });
    }

    /// Remove every entry with `key`, leaving comments and other lines untouched.
    pub fn remove(&mut self, key: &str) {
        self.lines.retain(|line| match line {
            EnvLine::Pair { key: k, .. } => k != key,
            _ => true,
        });
    }

    /// Return all key-value pairs in order.
    #[must_use]
    pub fn pairs(&self) -> Vec<(&str, &str)> {
        self.lines
            .iter()
            .filter_map(|line| match line {
                EnvLine::Pair { key, value, .. } => Some((key.as_str(), value.as_str())),
                _ => None,
            })
            .collect()
    }

    /// Serialize back to `.env` text preserving comments and blank lines.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            match line {
                EnvLine::Blank(raw) | EnvLine::Comment(raw) => {
                    let _ = writeln!(out, "{raw}");
                }
                EnvLine::Pair {
                    key,
                    value,
                    quoted,
                    exported,
                } => {
                    let prefix = if *exported { "export " } else { "" };
                    if *quoted {
                        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
                        let _ = writeln!(out, "{prefix}{key}=\"{escaped}\"");
                    } else {
                        let _ = writeln!(out, "{prefix}{key}={value}");
                    }
                }
            }
        }
        out
    }
}

/// Replace `path` with `tmp`, keeping the original if swapping fails.
///
/// Unix renames over the destination directly. Windows fails when the destination exists,
/// so the original is moved aside first and put back on failure.
pub fn replace_file_safely(tmp: &Path, path: &Path) -> Result<(), CoreError> {
    match std::fs::rename(tmp, path) {
        Ok(()) => return Ok(()),
        Err(error) if !path.exists() => return Err(error.into()),
        Err(_) => {}
    }
    let backup = path.with_file_name(".env.opendev.bak");
    let _ = std::fs::remove_file(&backup);
    std::fs::rename(path, &backup)?;
    match std::fs::rename(tmp, path) {
        Ok(()) => {
            let _ = std::fs::remove_file(&backup);
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::rename(&backup, path);
            let _ = std::fs::remove_file(tmp);
            Err(error.into())
        }
    }
}

/// Write a `.env` file atomically through a unique sibling temp file (mode 0600 on Unix).
pub fn write_env_file(path: &Path, contents: &str) -> Result<(), CoreError> {
    let tmp = path.with_file_name(format!(".env.opendev-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<(), CoreError> {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&tmp)?;
        std::io::Write::write_all(&mut file, contents.as_bytes())?;
        file.sync_all()?;
        drop(file);
        replace_file_safely(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_comments_and_updates_values_in_place() {
        let raw = "# Application config\nAPP_NAME=\"OpenDEV\"\n\nDB_PORT=3306\n";
        let mut env = EnvFile::parse(raw);
        assert_eq!(env.get("APP_NAME"), Some("OpenDEV"));
        assert_eq!(env.get("DB_PORT"), Some("3306"));

        env.set("DB_PORT", "3307");
        env.set("APP_URL", "https://myapp.test");

        let rendered = env.render();
        assert!(rendered.starts_with("# Application config\n"));
        assert!(rendered.contains("APP_NAME=\"OpenDEV\"\n\nDB_PORT=3307\n"));
        assert!(rendered.contains("APP_URL=https://myapp.test\n"));
    }

    #[test]
    fn removes_keys_and_validates_names_and_values() {
        let mut env = EnvFile::parse("# keep me\nAPP_ENV=local\nDB_PORT=3306\n");
        env.remove("DB_PORT");
        let rendered = env.render();
        assert!(rendered.contains("# keep me"));
        assert!(!rendered.contains("DB_PORT"));
        assert_eq!(env.pairs(), vec![("APP_ENV", "local")]);

        assert!(is_valid_env_key("APP_KEY"));
        assert!(is_valid_env_key("_private1"));
        assert!(!is_valid_env_key("1BAD"));
        assert!(!is_valid_env_key("WITH-DASH"));
        assert!(!is_valid_env_key(""));

        assert!(is_valid_env_value("https://shop.test"));
        assert!(!is_valid_env_value("line\nbreak"));
    }

    #[test]
    fn merges_variables_and_keeps_comments() {
        let existing = "# Mail\nMAIL_MAILER=log\nDB_PORT=3306\nLEGACY=1\n\n# Trailing note\n";
        let merged = merge_env_file(
            existing,
            &[
                ("MAIL_MAILER".to_string(), "log".to_string()),
                ("DB_PORT".to_string(), "3307".to_string()),
                ("APP_ENV".to_string(), "local".to_string()),
            ],
        );
        assert!(merged.starts_with("# Mail\nMAIL_MAILER=log\nDB_PORT=3307\n"));
        assert!(!merged.contains("LEGACY"), "dropped keys are removed");
        assert!(merged.contains("\n# Trailing note\n"));
        assert!(merged.ends_with("APP_ENV=local\n"));

        let cleared = merge_env_file(&merged, &[]);
        assert!(!cleared.contains("DB_PORT"));
        assert!(cleared.contains("# Mail"));
    }

    #[test]
    fn preserves_export_prefix_and_roundtrips_quoted_values() {
        let raw = "export APP_ENV=local\nCACHE_PATH=C:\\temp\nQUOTED=\"say \\\"hi\\\" \\\\ bye\"\n";
        let mut env = EnvFile::parse(raw);
        assert_eq!(env.get("QUOTED"), Some("say \"hi\" \\ bye"));
        env.set("QUOTED", "say \"hi\" \\ bye");
        env.set("MESSAGE", "hello world");
        let rendered = env.render();
        assert!(rendered.contains("export APP_ENV=local\n"));
        assert!(rendered.contains("CACHE_PATH=C:\\temp\n"));
        assert!(rendered.contains("MESSAGE=\"hello world\"\n"));
        let reparsed = EnvFile::parse(&rendered);
        assert_eq!(reparsed.get("QUOTED"), Some("say \"hi\" \\ bye"));
        assert_eq!(reparsed.get("APP_ENV"), Some("local"));
    }

    #[test]
    fn writes_env_file_atomically_without_leaking_temp_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join(".env");
        std::fs::write(&path, "OLD=1\n").expect("write original");
        write_env_file(&path, "NEW=2\n").expect("write env");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "NEW=2\n");
        assert_eq!(
            std::fs::read_dir(dir.path()).expect("read dir").count(),
            1,
            "temp file must be removed"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn safely_replaces_an_existing_env_file() {
        let tmp_dir = tempfile::tempdir().expect("tempdir");
        let path = tmp_dir.path().join(".env");
        let tmp = tmp_dir.path().join(".env.opendev.tmp");
        std::fs::write(&path, "OLD=1\n").expect("write original");
        std::fs::write(&tmp, "NEW=2\n").expect("write replacement");
        replace_file_safely(&tmp, &path).expect("replace");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "NEW=2\n");
        assert!(!tmp.exists());
    }
}
