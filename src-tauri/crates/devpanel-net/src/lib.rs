//! Local `.test` DNS, Caddy reverse proxy configuration, local TLS CA, tunnels, and Conflict Guard.

use std::fmt::Write as _;
use std::path::Path;

use devpanel_core::{is_valid_local_domain, is_valid_proxy_upstream, ProxyRoute, SiteRecord};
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

fn escape_caddy_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

/// Generate a Caddyfile binding strictly to `127.0.0.1` for all configured sites and proxy routes.
///
/// Entries whose domain or upstream fails validation are skipped so a corrupt or
/// hand-edited database row can never inject directives into the Caddyfile.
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
        let domain = site.domain.trim().to_lowercase();
        if !is_valid_local_domain(&domain) {
            continue;
        }
        let scheme = if site.https_enabled { "https" } else { "http" };
        let root_path = Path::new(&site.path).join(&site.document_root);
        let root = escape_caddy_string(&root_path.to_string_lossy());
        let _ = writeln!(out, "{scheme}://{domain} {{");
        let _ = writeln!(out, "\tbind 127.0.0.1");
        let _ = writeln!(out, "\troot * \"{root}\"");
        let _ = writeln!(out, "\tencode gzip zstd");
        let _ = writeln!(out, "\tfile_server");
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }

    for route in routes {
        let domain = route.domain.trim().to_lowercase();
        let upstream = route.upstream.trim();
        if !is_valid_local_domain(&domain) || !is_valid_proxy_upstream(upstream) {
            continue;
        }
        let _ = writeln!(out, "https://{domain} {{");
        let _ = writeln!(out, "\tbind 127.0.0.1");
        let _ = writeln!(out, "\treverse_proxy {upstream}");
        let _ = writeln!(out, "}}");
        let _ = writeln!(out);
    }

    out
}

/// Validate a proxy route: a plain `*.test` domain and a localhost origin with an explicit port.
pub fn validate_proxy_route(domain: &str, upstream: &str) -> Result<(), NetError> {
    let domain = domain.trim().to_lowercase();
    if !is_valid_local_domain(&domain) {
        return Err(NetError::InvalidConfig(format!(
            "'{domain}' is not a valid local domain"
        )));
    }
    let upstream = upstream.trim();
    if !upstream.starts_with("http://") && !upstream.starts_with("https://") {
        return Err(NetError::InvalidConfig(
            "upstream must start with http:// or https://".to_string(),
        ));
    }
    if !is_valid_proxy_upstream(upstream) {
        return Err(NetError::InvalidConfig(
            "upstream must be a localhost origin with an explicit non-zero port and no path"
                .to_string(),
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
    fn caddyfile_escapes_paths_and_skips_invalid_rows() {
        let site = SiteRecord {
            id: "1".to_string(),
            name: "Weird".to_string(),
            domain: "weird.test".to_string(),
            path: "/srv/with \"quote\" and \\slash".to_string(),
            document_root: "public".to_string(),
            php_version: None,
            node_version: None,
            https_enabled: true,
            xdebug_enabled: false,
            created_at: "2026-12-07T00:00:00Z".to_string(),
        };
        let injected = SiteRecord {
            domain: "evil.test\nfile_server /etc/passwd".to_string(),
            ..site.clone()
        };
        let root = escape_caddy_string(
            &Path::new(&site.path)
                .join(&site.document_root)
                .to_string_lossy(),
        );
        let cfg = generate_caddyfile(&[site, injected], &[], 8080, 8443);
        assert!(cfg.contains(&format!("root * \"{root}\"")));
        assert!(root.contains(r#"\"quote\""#));
        assert!(root.contains(r#"\\slash"#));
        assert!(!cfg.contains("evil.test"));
        assert!(!cfg.contains("/etc/passwd"));

        let bad_route = ProxyRoute {
            id: "r1".to_string(),
            domain: "api.test".to_string(),
            upstream: "http://example.com:3000".to_string(),
            created_at: "2026-12-07T00:00:00Z".to_string(),
        };
        assert!(!generate_caddyfile(&[], &[bad_route], 8080, 8443).contains("api.test"));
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
