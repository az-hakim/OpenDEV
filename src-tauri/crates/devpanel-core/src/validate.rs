//! Validation shared by site creation, proxy routes, profile import, and Caddyfile generation.

/// Check that a domain is a plain, local-style hostname (at least one dot, ASCII labels).
#[must_use]
pub fn is_valid_local_domain(domain: &str) -> bool {
    let domain = domain.trim();
    if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    labels.iter().all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

/// Check that a proxy upstream is an HTTP(S) origin on localhost with an explicit port.
#[must_use]
pub fn is_valid_proxy_upstream(upstream: &str) -> bool {
    let upstream = upstream.trim();
    let Some(rest) = upstream
        .strip_prefix("http://")
        .or_else(|| upstream.strip_prefix("https://"))
    else {
        return false;
    };
    if rest.contains(['/', '?', '#', '@']) {
        return false;
    }
    let Some((host, port)) = rest.rsplit_once(':') else {
        return false;
    };
    let port_ok = matches!(port.parse::<u16>(), Ok(parsed) if parsed != 0);
    port_ok && matches!(host, "127.0.0.1" | "localhost" | "[::1]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_local_domains_and_rejects_caddyfile_injection() {
        assert!(is_valid_local_domain("shop.test"));
        assert!(is_valid_local_domain("api.v2.test"));
        assert!(!is_valid_local_domain("localhost"));
        assert!(!is_valid_local_domain("shop.test\nfile_server"));
        assert!(!is_valid_local_domain("shop..test"));
        assert!(!is_valid_local_domain("-bad.test"));
        assert!(!is_valid_local_domain(""));
    }

    #[test]
    fn validates_localhost_upstreams() {
        assert!(is_valid_proxy_upstream("http://127.0.0.1:3000"));
        assert!(is_valid_proxy_upstream("https://localhost:8443"));
        assert!(is_valid_proxy_upstream("http://[::1]:8080"));
        assert!(!is_valid_proxy_upstream("http://example.com:3000"));
        assert!(!is_valid_proxy_upstream("http://127.0.0.1:3000/path"));
        assert!(!is_valid_proxy_upstream("http://127.0.0.1"));
        assert!(!is_valid_proxy_upstream("http://127.0.0.1:0"));
    }
}
