use std::path::Path;

/// Marker lines used when OpenDEV manages a fallback hosts-file block.
pub const HOSTS_BLOCK_START: &str = "# >>> DevPanel >>>";
/// End marker line for the managed hosts-file block.
pub const HOSTS_BLOCK_END: &str = "# <<< DevPanel <<<";

/// Pure helper that updates or inserts the marked OpenDEV/DevPanel block in hosts content.
#[must_use]
pub fn upsert_hosts_block(existing: &str, domains: &[String]) -> String {
    let stripped = remove_hosts_block(existing);
    if domains.is_empty() {
        return stripped;
    }

    let mut out = stripped;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(HOSTS_BLOCK_START);
    out.push('\n');
    for domain in domains {
        out.push_str("127.0.0.1 ");
        out.push_str(domain.trim());
        out.push('\n');
    }
    out.push_str(HOSTS_BLOCK_END);
    out.push('\n');
    out
}

/// Remove the marked OpenDEV/DevPanel block from hosts content cleanly.
#[must_use]
pub fn remove_hosts_block(existing: &str) -> String {
    let mut result = String::new();
    let mut in_block = false;
    for line in existing.lines() {
        let trimmed = line.trim();
        if trimmed == HOSTS_BLOCK_START {
            in_block = true;
            continue;
        }
        if trimmed == HOSTS_BLOCK_END {
            in_block = false;
            continue;
        }
        if !in_block {
            result.push_str(line);
            result.push('\n');
        }
    }
    result
}

/// Default hosts file path for the current platform module.
#[must_use]
pub fn default_hosts_path(os: devpanel_core::OsKind) -> &'static Path {
    match os {
        devpanel_core::OsKind::Windows => Path::new(r"C:\Windows\System32\drivers\etc\hosts"),
        devpanel_core::OsKind::MacOs | devpanel_core::OsKind::Linux => Path::new("/etc/hosts"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_block_upsert_and_clean_removal() {
        let base = "127.0.0.1 localhost\n::1 localhost\n";
        let domains = vec!["app.test".to_string(), "api.test".to_string()];
        let updated = upsert_hosts_block(base, &domains);

        assert!(updated.contains("127.0.0.1 localhost"));
        assert!(updated.contains("127.0.0.1 app.test"));
        assert!(updated.contains("127.0.0.1 api.test"));
        assert!(updated.contains(HOSTS_BLOCK_START));
        assert!(updated.contains(HOSTS_BLOCK_END));

        let restored = remove_hosts_block(&updated);
        assert_eq!(restored, base);
    }
}
