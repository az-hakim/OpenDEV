use std::fmt::Write as _;

/// A single line in a `.env` file, preserving formatting and comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvLine {
    /// Empty or whitespace-only line.
    Blank(String),
    /// Comment line starting with `#`.
    Comment(String),
    /// `KEY=VALUE` entry with optional inline comment.
    Pair {
        /// Environment variable name.
        key: String,
        /// Raw or unquoted value.
        value: String,
        /// Whether value was originally quoted.
        quoted: bool,
    },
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
                let key = left
                    .trim()
                    .strip_prefix("export ")
                    .unwrap_or(left.trim())
                    .trim();
                let right_trimmed = right.trim();
                let (value, quoted) = if (right_trimmed.starts_with('"')
                    && right_trimmed.ends_with('"')
                    && right_trimmed.len() >= 2)
                    || (right_trimmed.starts_with('\'')
                        && right_trimmed.ends_with('\'')
                        && right_trimmed.len() >= 2)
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
        let needs_quotes = value.contains(' ') || value.contains('#') || value.is_empty();

        for line in &mut self.lines {
            if let EnvLine::Pair {
                key: existing,
                value: existing_val,
                quoted,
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
                EnvLine::Pair { key, value, quoted } => {
                    if *quoted {
                        let escaped = value.replace('"', "\\\"");
                        let _ = writeln!(out, "{key}=\"{escaped}\"");
                    } else {
                        let _ = writeln!(out, "{key}={value}");
                    }
                }
            }
        }
        out
    }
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
}
