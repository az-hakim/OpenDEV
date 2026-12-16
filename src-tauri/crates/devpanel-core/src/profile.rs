//! Portable environment profiles (`devpanel.json`): export a machine's setup, import it elsewhere.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::error::CoreError;
use crate::models::{
    AppSettings, InstalledRuntime, ProxyRoute, RuntimeKind, SiteRecord, DEFAULT_PROFILE_SCHEMA,
};
use crate::validate::{is_valid_local_domain, is_valid_proxy_upstream};

/// File name used when exporting a profile into a folder.
pub const PROFILE_FILE_NAME: &str = "devpanel.json";

/// Portable snapshot of sites, proxy routes, default runtimes, and settings.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct EnvironmentProfile {
    /// Profile schema version; imports accept the current version only.
    pub schema_version: u32,
    /// ISO-8601 export timestamp.
    pub exported_at: String,
    /// Application settings; the value is the default and may be missing in older files.
    #[serde(default)]
    pub settings: AppSettings,
    /// Sites to recreate.
    #[serde(default)]
    pub sites: Vec<ProfileSite>,
    /// Reverse-proxy routes to recreate.
    #[serde(default)]
    pub proxy_routes: Vec<ProfileRoute>,
    /// Default runtime versions to activate when the version is installed.
    #[serde(default)]
    pub runtimes: Vec<ProfileRuntime>,
}

/// Site entry inside a profile (no database id or install timestamp).
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct ProfileSite {
    /// Short project name.
    pub name: String,
    /// Local domain.
    pub domain: String,
    /// Absolute project path on the exporting machine.
    pub path: String,
    /// Document root relative to `path`.
    pub document_root: String,
    /// PHP version pin, if any.
    pub php_version: Option<String>,
    /// Node.js version pin, if any.
    pub node_version: Option<String>,
    /// Whether HTTPS is enabled.
    pub https_enabled: bool,
    /// Whether Xdebug is enabled.
    pub xdebug_enabled: bool,
}

/// Proxy route entry inside a profile.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct ProfileRoute {
    /// Local domain.
    pub domain: String,
    /// Localhost upstream origin.
    pub upstream: String,
}

/// Default runtime version entry inside a profile.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct ProfileRuntime {
    /// Runtime kind.
    pub kind: RuntimeKind,
    /// Version that should become the default.
    pub version: String,
}

/// Result of importing a profile, so the UI can report what was skipped.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq, Default)]
pub struct ProfileImportSummary {
    /// Sites added to the database.
    pub sites_created: u32,
    /// Sites skipped because the domain already exists.
    pub sites_skipped: u32,
    /// Proxy routes created or updated.
    pub routes_applied: u32,
    /// Proxy routes skipped because the domain belongs to a site.
    pub routes_skipped: u32,
    /// Runtime defaults activated.
    pub defaults_applied: u32,
    /// Runtime pins whose version is not installed on this machine.
    pub runtimes_missing: Vec<String>,
}

impl EnvironmentProfile {
    /// Build a profile from the current database state.
    #[must_use]
    pub fn from_state(
        settings: AppSettings,
        sites: &[SiteRecord],
        routes: &[ProxyRoute],
        runtimes: &[InstalledRuntime],
    ) -> Self {
        Self {
            schema_version: DEFAULT_PROFILE_SCHEMA,
            exported_at: chrono::Utc::now().to_rfc3339(),
            settings,
            sites: sites
                .iter()
                .map(|site| ProfileSite {
                    name: site.name.clone(),
                    domain: site.domain.clone(),
                    path: site.path.clone(),
                    document_root: site.document_root.clone(),
                    php_version: site.php_version.clone(),
                    node_version: site.node_version.clone(),
                    https_enabled: site.https_enabled,
                    xdebug_enabled: site.xdebug_enabled,
                })
                .collect(),
            proxy_routes: routes
                .iter()
                .map(|route| ProfileRoute {
                    domain: route.domain.clone(),
                    upstream: route.upstream.clone(),
                })
                .collect(),
            runtimes: runtimes
                .iter()
                .filter(|runtime| runtime.is_default)
                .map(|runtime| ProfileRuntime {
                    kind: runtime.kind,
                    version: runtime.version.clone(),
                })
                .collect(),
        }
    }

    /// Serialize to pretty JSON so the exported file is reviewable in a diff.
    pub fn to_json(&self) -> Result<String, CoreError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Parse and validate a profile read from disk.
    pub fn from_json(raw: &str) -> Result<Self, CoreError> {
        let profile: Self = serde_json::from_str(raw)?;
        if profile.schema_version != DEFAULT_PROFILE_SCHEMA {
            return Err(CoreError::Validation(format!(
                "unsupported profile schema version {}",
                profile.schema_version
            )));
        }
        if let Some(site) = profile
            .sites
            .iter()
            .find(|site| site.name.trim().is_empty() || site.path.trim().is_empty())
        {
            return Err(CoreError::Validation(format!(
                "site '{}' needs both a name and a path",
                site.domain
            )));
        }
        if let Some(site) = profile
            .sites
            .iter()
            .find(|site| !is_valid_local_domain(&site.domain))
        {
            return Err(CoreError::Validation(format!(
                "site '{}' has an invalid domain '{}'",
                site.name, site.domain
            )));
        }
        if let Some(route) = profile.proxy_routes.iter().find(|route| {
            !is_valid_local_domain(&route.domain) || !is_valid_proxy_upstream(&route.upstream)
        }) {
            return Err(CoreError::Validation(format!(
                "proxy route '{}' -> '{}' is invalid",
                route.domain, route.upstream
            )));
        }
        Ok(profile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site() -> SiteRecord {
        SiteRecord {
            id: "s1".to_string(),
            name: "Shop".to_string(),
            domain: "shop.test".to_string(),
            path: "/srv/shop".to_string(),
            document_root: "public".to_string(),
            php_version: Some("8.3".to_string()),
            node_version: None,
            https_enabled: true,
            xdebug_enabled: false,
            created_at: "2026-12-07T00:00:00Z".to_string(),
        }
    }

    fn runtime(id: &str, version: &str, is_default: bool) -> InstalledRuntime {
        InstalledRuntime {
            id: id.to_string(),
            kind: RuntimeKind::Php,
            version: version.to_string(),
            install_path: format!("/runtimes/php/{version}"),
            sha256: "a".repeat(64),
            is_default,
            installed_at: "2026-12-07T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn round_trips_sites_routes_and_default_runtimes() {
        let routes = vec![ProxyRoute {
            id: "r1".to_string(),
            domain: "api.test".to_string(),
            upstream: "http://127.0.0.1:3000".to_string(),
            created_at: "2026-12-07T00:00:00Z".to_string(),
        }];
        let runtimes = vec![
            runtime("php-8.3", "8.3.0", false),
            runtime("php-8.4", "8.4.0", true),
        ];

        let profile =
            EnvironmentProfile::from_state(AppSettings::default(), &[site()], &routes, &runtimes);
        assert_eq!(
            profile.runtimes.len(),
            1,
            "only default runtimes are pinned"
        );
        assert_eq!(profile.sites[0].name, "Shop");

        let json = profile.to_json().expect("serialize profile");
        let parsed = EnvironmentProfile::from_json(&json).expect("parse profile");
        assert_eq!(parsed, profile);
    }

    #[test]
    fn rejects_invalid_domains_and_upstreams_on_import() {
        let mut profile = EnvironmentProfile {
            schema_version: DEFAULT_PROFILE_SCHEMA,
            exported_at: "2026-12-07T00:00:00Z".to_string(),
            settings: AppSettings::default(),
            sites: vec![ProfileSite {
                name: "Bad".to_string(),
                domain: "bad.test\n}".to_string(),
                path: "/srv/bad".to_string(),
                document_root: ".".to_string(),
                php_version: None,
                node_version: None,
                https_enabled: true,
                xdebug_enabled: false,
            }],
            proxy_routes: Vec::new(),
            runtimes: Vec::new(),
        };
        assert!(EnvironmentProfile::from_json(
            &serde_json::to_string(&profile).expect("serialize")
        )
        .is_err());

        profile.sites.clear();
        profile.proxy_routes.push(ProfileRoute {
            domain: "api.test".to_string(),
            upstream: "http://example.com:3000".to_string(),
        });
        assert!(EnvironmentProfile::from_json(
            &serde_json::to_string(&profile).expect("serialize")
        )
        .is_err());
    }

    #[test]
    fn rejects_future_schema_and_incomplete_sites() {
        let mut profile = EnvironmentProfile {
            schema_version: 99,
            exported_at: "2026-12-07T00:00:00Z".to_string(),
            settings: AppSettings::default(),
            sites: Vec::new(),
            proxy_routes: Vec::new(),
            runtimes: Vec::new(),
        };
        assert!(EnvironmentProfile::from_json(
            &serde_json::to_string(&profile).expect("serialize")
        )
        .is_err());

        profile.schema_version = DEFAULT_PROFILE_SCHEMA;
        profile.sites.push(ProfileSite {
            name: "Shop".to_string(),
            domain: "shop.test".to_string(),
            path: "  ".to_string(),
            document_root: ".".to_string(),
            php_version: None,
            node_version: None,
            https_enabled: true,
            xdebug_enabled: false,
        });
        assert!(EnvironmentProfile::from_json(
            &serde_json::to_string(&profile).expect("serialize")
        )
        .is_err());
    }
}
