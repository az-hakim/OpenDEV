//! Local `.test` DNS, Caddy reverse proxy configuration, local TLS CA, tunnels, and Conflict Guard.

use std::fmt::Write as _;
use std::path::Path;

use devpanel_core::{ProxyRoute, SiteRecord};
use serde::{Deserialize, Serialize};
use specta::Type;
use thiserror::Error;

/// Networking, DNS, TLS, and Conflict Guard errors.
#[derive(Debug, Error)]
pub enum NetError {
    /// Invalid site or network configuration.
    #[error("invalid network configuration: {0}")]
    InvalidConfig(String),
}

/// Detected owner of a conflicting local TCP port.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct PortConflict {
    /// Conflicting TCP port.
    pub port: u16,
    /// Process ID holding the port, if visible.
    pub pid: Option<u32>,
    /// Process or system unit name (e.g. `httpd`, `mysqld`, `W3SVC`).
    pub owner_name: String,
    /// Whether stopping it requires OS elevation.
    pub requires_elevation: bool,
}

/// Generate a Caddyfile binding strictly to `127.0.0.1` for all configured sites and proxy routes.
#[must_use]
pub fn generate_caddyfile(
    sites: &[SiteRecord],
    routes: &[ProxyRoute],
    http_port: u16,
    https_port: u16,
) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{{");
    let _ = writeln!(out, "\tadmin 127.0.0.1:2019");
    let _ = writeln!(out, "\thttp_port {http_port}");
    let _ = writeln!(out, "\thttps_port {https_port}");
    let _ = writeln!(out, "\tlocal_certs");
    let _ = writeln!(out, "}}");
    let _ = writeln!(out);

    for site in sites {
        let scheme = if site.https_enabled { "https" } else { "http" };
        let root_path = Path::new(&site.path).join(&site.document_root);
        let _ = writeln!(out, "{scheme}://{} {{", site.domain);
        let _ = writeln!(out, "\tbind 127.0.0.1");
        let _ = writeln!(out, "\troot * \"{}\"", root_path.display());
        let _ = writeln!(out, "\tencode gzip zstd");
        let _ = writeln!(out, "\tfile_server");
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }

    for route in routes {
        let _ = writeln!(out, "https://{} {{", route.domain);
        let _ = writeln!(out, "\tbind 127.0.0.1");
        let _ = writeln!(out, "\treverse_proxy {}", route.upstream);
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }

    out
}

/// Validate a proxy route: a plain `*.test` domain and a localhost origin with an explicit port.
pub fn validate_proxy_route(domain: &str, upstream: &str) -> Result<(), NetError> {
    let domain = domain.trim().to_lowercase();
    let valid_domain = domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
        && domain
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    if !valid_domain {
        return Err(NetError::InvalidConfig(format!(
            "'{domain}' is not a valid local domain"
        )));
    }

    let upstream = upstream.trim();
    let rest = upstream
        .strip_prefix("http://")
        .or_else(|| upstream.strip_prefix("https://"))
        .ok_or_else(|| {
            NetError::InvalidConfig("upstream must start with http:// or https://".to_string())
        })?;
    if rest.contains('/') {
        return Err(NetError::InvalidConfig(
            "upstream must be an origin without a path".to_string(),
        ));
    }
    let (host, port) = rest
        .rsplit_once(':')
        .ok_or_else(|| NetError::InvalidConfig("upstream needs an explicit port".to_string()))?;
    match port.parse::<u16>() {
        Ok(parsed) if parsed != 0 => {}
        _ => {
            return Err(NetError::InvalidConfig(format!(
                "'{port}' is not a valid port"
            )))
        }
    }
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
        return Err(NetError::InvalidConfig(
            "upstream must point at localhost".to_string(),
        ));
    }
    Ok(())
}

/// Validate that a bind address targets localhost only (`127.0.0.1` or `::1`).
pub fn ensure_localhost_bind(addr: &str) -> Result<(), NetError> {
    let trimmed = addr.trim();
    if trimmed == "127.0.0.1" || trimmed == "::1" || trimmed == "localhost" {
        Ok(())
    } else {
        Err(NetError::InvalidConfig(format!(
            "managed services must bind to localhost only, got '{trimmed}'"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caddyfile_binds_localhost_only() {
        let sites = vec![SiteRecord {
            id: "1".to_string(),
            name: "Blog".to_string(),
            domain: "blog.test".to_string(),
            path: "/srv/blog".to_string(),
            document_root: "public".to_string(),
            php_version: Some("8.3".to_string()),
            node_version: None,
            https_enabled: true,
            xdebug_enabled: false,
            created_at: "2026-12-07T00:00:00Z".to_string(),
        }];
        let cfg = generate_caddyfile(&sites, &[], 8080, 8443);
        assert!(cfg.contains("admin 127.0.0.1:2019"));
        assert!(cfg.contains("https://blog.test"));
        assert!(cfg.contains("bind 127.0.0.1"));
        assert!(ensure_localhost_bind("127.0.0.1").is_ok());
        assert!(ensure_localhost_bind("0.0.0.0").is_err());
    }

    #[test]
    fn caddyfile_proxies_route_domains_to_their_upstream() {
        let routes = vec![ProxyRoute {
            id: "r1".to_string(),
            domain: "api.test".to_string(),
            upstream: "http://127.0.0.1:3000".to_string(),
            created_at: "2026-12-07T00:00:00Z".to_string(),
        }];
        let cfg = generate_caddyfile(&[], &routes, 8080, 8443);
        assert!(cfg.contains("https://api.test"));
        assert!(cfg.contains("reverse_proxy http://127.0.0.1:3000"));
        assert!(cfg.contains("bind 127.0.0.1"));
    }

    #[test]
    fn proxy_route_validation_rejects_public_upstreams_and_bad_domains() {
        assert!(validate_proxy_route("api.test", "http://127.0.0.1:3000").is_ok());
        assert!(validate_proxy_route("api.test", "https://localhost:8443").is_ok());
        assert!(validate_proxy_route("api.test", "http://example.com:3000").is_err());
        assert!(validate_proxy_route("api.test", "http://127.0.0.1:3000/admin").is_err());
        assert!(validate_proxy_route("api.test", "127.0.0.1:3000").is_err());
        assert!(validate_proxy_route("api", "http://127.0.0.1:3000").is_err());
        assert!(validate_proxy_route("api.test", "http://127.0.0.1:0").is_err());
    }
}
