//! Project-local ORM detection and the fixed allow-list of ORM CLI actions.

use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use specta::Type;

/// ORM frameworks detected through project manifests and config files.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum OrmKind {
    /// Prisma ORM.
    Prisma,
    /// Drizzle ORM and drizzle-kit.
    Drizzle,
    /// TypeORM.
    TypeOrm,
    /// Sequelize.
    Sequelize,
    /// MikroORM.
    MikroOrm,
    /// Knex query builder and migration CLI.
    Knex,
}

impl OrmKind {
    /// Stable lowercase identifier used by IPC and the UI.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Prisma => "prisma",
            Self::Drizzle => "drizzle",
            Self::TypeOrm => "typeorm",
            Self::Sequelize => "sequelize",
            Self::MikroOrm => "mikroorm",
            Self::Knex => "knex",
        }
    }

    /// Human-readable framework name.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Prisma => "Prisma",
            Self::Drizzle => "Drizzle",
            Self::TypeOrm => "TypeORM",
            Self::Sequelize => "Sequelize",
            Self::MikroOrm => "MikroORM",
            Self::Knex => "Knex",
        }
    }
}

/// Metadata for an allow-listed ORM CLI action shown in the UI.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct OrmAction {
    /// Stable action identifier validated by the backend.
    pub id: String,
    /// Button label.
    pub label: String,
    /// Short explanation of what the command does.
    pub description: String,
    /// Whether the UI must require a two-click confirmation first.
    pub requires_confirmation: bool,
}

/// Detected ORM in a registered site.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct SiteOrm {
    /// Site identifier.
    pub site_id: String,
    /// Site display name.
    pub site_name: String,
    /// Absolute project folder path.
    pub site_path: String,
    /// Detected ORM.
    pub kind: OrmKind,
    /// Installed project-local CLI version, when present.
    pub cli_version: Option<String>,
    /// Whether the project-local CLI package exists under `node_modules`.
    pub cli_installed: bool,
    /// Detected schema or config files relative to the project folder.
    pub config_files: Vec<String>,
    /// Allow-listed actions for this ORM.
    pub actions: Vec<OrmAction>,
}

/// Result of running an allow-listed ORM CLI action.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct OrmCommandOutput {
    /// ORM whose CLI ran.
    pub kind: OrmKind,
    /// Action identifier that ran.
    pub action: String,
    /// Whether the command exited successfully.
    pub success: bool,
    /// Process exit code when available.
    pub exit_code: Option<i32>,
    /// Captured standard output (truncated).
    pub stdout: String,
    /// Captured standard error (truncated).
    pub stderr: String,
}

/// Static definition of one ORM integration.
struct OrmDefinition {
    package: &'static str,
    bin_key: &'static str,
    dependency_markers: &'static [&'static str],
    config_files: &'static [&'static str],
}

fn definition(kind: OrmKind) -> &'static OrmDefinition {
    static PRISMA: OrmDefinition = OrmDefinition {
        package: "prisma",
        bin_key: "prisma",
        dependency_markers: &["prisma", "@prisma/client"],
        config_files: &[
            "prisma/schema.prisma",
            "prisma.config.ts",
            "prisma.config.js",
            "prisma.config.mjs",
            "prisma.config.cjs",
            "prisma.config.json",
        ],
    };
    static DRIZZLE: OrmDefinition = OrmDefinition {
        package: "drizzle-kit",
        bin_key: "drizzle-kit",
        dependency_markers: &["drizzle-kit", "drizzle-orm"],
        config_files: &[
            "drizzle.config.ts",
            "drizzle.config.js",
            "drizzle.config.mjs",
            "drizzle.config.cjs",
            "drizzle.config.json",
        ],
    };
    static TYPEORM: OrmDefinition = OrmDefinition {
        package: "typeorm",
        bin_key: "typeorm",
        dependency_markers: &["typeorm"],
        config_files: &[
            "ormconfig.json",
            "ormconfig.js",
            "ormconfig.ts",
            "ormconfig.yml",
            "data-source.ts",
            "src/data-source.ts",
        ],
    };
    static SEQUELIZE: OrmDefinition = OrmDefinition {
        package: "sequelize-cli",
        bin_key: "sequelize",
        dependency_markers: &["sequelize", "sequelize-cli"],
        config_files: &[
            ".sequelizerc",
            "config/config.json",
            "config/config.js",
            "config/config.ts",
        ],
    };
    static MIKRO_ORM: OrmDefinition = OrmDefinition {
        package: "@mikro-orm/cli",
        bin_key: "mikro-orm",
        dependency_markers: &["@mikro-orm/core", "@mikro-orm/cli"],
        config_files: &[
            "mikro-orm.config.ts",
            "mikro-orm.config.js",
            "mikro-orm.config.mjs",
            "mikro-orm.config.cjs",
            "mikro-orm.config.json",
        ],
    };
    static KNEX: OrmDefinition = OrmDefinition {
        package: "knex",
        bin_key: "knex",
        dependency_markers: &["knex"],
        config_files: &["knexfile.js", "knexfile.ts", "knexfile.cjs", "knexfile.mjs"],
    };

    match kind {
        OrmKind::Prisma => &PRISMA,
        OrmKind::Drizzle => &DRIZZLE,
        OrmKind::TypeOrm => &TYPEORM,
        OrmKind::Sequelize => &SEQUELIZE,
        OrmKind::MikroOrm => &MIKRO_ORM,
        OrmKind::Knex => &KNEX,
    }
}

/// One allow-listed CLI action with fixed arguments.
pub struct ActionSpec {
    /// Stable action identifier.
    pub id: &'static str,
    /// Button label.
    pub label: &'static str,
    /// Short description.
    pub description: &'static str,
    /// Fixed arguments appended after the local CLI script.
    pub args: &'static [&'static str],
    /// Whether the UI must require a two-click confirmation.
    pub requires_confirmation: bool,
}

static PRISMA_ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: "validate",
        label: "Validate schema",
        description: "Check the Prisma schema for errors.",
        args: &["validate"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "generate",
        label: "Generate client",
        description: "Regenerate the Prisma client from the schema.",
        args: &["generate"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migrate-status",
        label: "Migration status",
        description: "Show pending and applied Prisma migrations.",
        args: &["migrate", "status"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migrate-deploy",
        label: "Apply migrations",
        description: "Apply pending Prisma migrations to the database.",
        args: &["migrate", "deploy"],
        requires_confirmation: true,
    },
];

static PRISMA8_ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: "contract-emit",
        label: "Emit contract",
        description: "Validate the Prisma 8 PSL contract and emit its generated artifacts.",
        args: &["contract", "emit"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migration-plan",
        label: "Plan migration",
        description: "Plan a new Prisma migration from contract changes.",
        args: &["migration", "plan"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migration-status",
        label: "Migration status",
        description: "Show the Prisma migration path and pending status.",
        args: &["migration", "status"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "db-migrate",
        label: "Apply migrations",
        description: "Apply planned Prisma migrations to the database.",
        args: &["db", "migrate"],
        requires_confirmation: true,
    },
];

static DRIZZLE_ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: "check",
        label: "Check migrations",
        description: "Check the migration folder for collisions and conflicts.",
        args: &["check"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "generate",
        label: "Generate migration",
        description: "Generate SQL migrations from the Drizzle schema.",
        args: &["generate"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migrate",
        label: "Apply migrations",
        description: "Apply pending Drizzle migrations to the database.",
        args: &["migrate"],
        requires_confirmation: true,
    },
    ActionSpec {
        id: "push",
        label: "Push schema",
        description: "Push the Drizzle schema to the database directly; can alter or drop objects.",
        args: &["push"],
        requires_confirmation: true,
    },
];

fn action_specs(kind: OrmKind, cli_version: Option<&str>) -> &'static [ActionSpec] {
    match kind {
        OrmKind::Prisma => {
            if cli_version
                .and_then(version_major)
                .is_some_and(|major| major >= 8)
            {
                PRISMA8_ACTIONS
            } else {
                PRISMA_ACTIONS
            }
        }
        OrmKind::Drizzle => DRIZZLE_ACTIONS,
        OrmKind::TypeOrm | OrmKind::Sequelize | OrmKind::MikroOrm | OrmKind::Knex => &[],
    }
}

fn version_major(version: &str) -> Option<u32> {
    version
        .trim_start_matches('v')
        .split('.')
        .next()?
        .parse()
        .ok()
}

/// Look up an allow-listed action for an ORM and CLI version.
#[must_use]
pub fn find_action(
    kind: OrmKind,
    cli_version: Option<&str>,
    action_id: &str,
) -> Option<&'static ActionSpec> {
    action_specs(kind, cli_version)
        .iter()
        .find(|spec| spec.id == action_id)
}

/// List allow-listed actions for an ORM and CLI version.
#[must_use]
pub fn orm_actions(kind: OrmKind, cli_version: Option<&str>) -> Vec<OrmAction> {
    action_specs(kind, cli_version)
        .iter()
        .map(|spec| OrmAction {
            id: spec.id.to_string(),
            label: spec.label.to_string(),
            description: spec.description.to_string(),
            requires_confirmation: spec.requires_confirmation,
        })
        .collect()
}

/// Detect all supported ORMs in a project folder.
#[must_use]
pub fn detect_site_orms(site_id: &str, site_name: &str, site_path: &Path) -> Vec<SiteOrm> {
    let packages = declared_packages(site_path);
    let mut found = Vec::new();
    for kind in [
        OrmKind::Prisma,
        OrmKind::Drizzle,
        OrmKind::TypeOrm,
        OrmKind::Sequelize,
        OrmKind::MikroOrm,
        OrmKind::Knex,
    ] {
        let def = definition(kind);
        let config_files = config_files(site_path, kind);
        let declared = def
            .dependency_markers
            .iter()
            .any(|marker| packages.contains(*marker));
        if !declared && config_files.is_empty() {
            continue;
        }
        let cli_version = cli_version(site_path, kind);
        found.push(SiteOrm {
            site_id: site_id.to_string(),
            site_name: site_name.to_string(),
            site_path: site_path.to_string_lossy().to_string(),
            kind,
            cli_installed: resolve_cli_script(site_path, kind).is_ok(),
            cli_version: cli_version.clone(),
            config_files,
            actions: orm_actions(kind, cli_version.as_deref()),
        });
    }
    found
}

/// Read the installed project-local CLI package version, when present.
#[must_use]
pub fn cli_version(site_path: &Path, kind: OrmKind) -> Option<String> {
    let manifest_path = site_path
        .join("node_modules")
        .join(definition(kind).package)
        .join("package.json");
    let raw = std::fs::read_to_string(manifest_path).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&raw).ok()?;
    manifest
        .get("version")
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string)
}

/// Resolve the project-local CLI script for an ORM from its `package.json` bin entry.
pub fn resolve_cli_script(site_path: &Path, kind: OrmKind) -> Result<PathBuf, String> {
    let def = definition(kind);
    let package_dir = site_path.join("node_modules").join(def.package);
    let manifest_path = package_dir.join("package.json");
    let raw = std::fs::read_to_string(&manifest_path).map_err(|_| {
        format!(
            "{} is not installed in this project's node_modules; run your package manager's install first",
            def.package
        )
    })?;
    let manifest: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|error| format!("invalid {} package.json: {error}", def.package))?;
    let relative_raw = match manifest.get("bin") {
        Some(serde_json::Value::String(path)) => Some(path.as_str()),
        Some(serde_json::Value::Object(entries)) => entries
            .get(def.bin_key)
            .and_then(serde_json::Value::as_str)
            .or_else(|| {
                if entries.len() == 1 {
                    entries.values().next().and_then(serde_json::Value::as_str)
                } else {
                    None
                }
            }),
        _ => None,
    }
    .ok_or_else(|| {
        format!(
            "{} does not declare a {} CLI binary",
            def.package, def.bin_key
        )
    })?;

    let relative = Path::new(relative_raw);
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!(
            "{} CLI path escapes its package directory",
            def.package
        ));
    }
    let script = package_dir.join(relative);
    let canonical_package = package_dir
        .canonicalize()
        .map_err(|error| format!("cannot resolve {} package directory: {error}", def.package))?;
    let canonical_script = script
        .canonicalize()
        .map_err(|error| format!("cannot resolve {} CLI script: {error}", def.package))?;
    if !canonical_script.starts_with(&canonical_package) || !canonical_script.is_file() {
        return Err(format!("{} CLI script is outside its package", def.package));
    }
    Ok(canonical_script)
}

fn declared_packages(site_path: &Path) -> HashSet<String> {
    let mut names = HashSet::new();
    let manifest_path = site_path.join("package.json");
    let Ok(metadata) = std::fs::metadata(&manifest_path) else {
        return names;
    };
    if !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 {
        return names;
    }
    let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
        return names;
    };
    let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return names;
    };
    for section in [
        "dependencies",
        "devDependencies",
        "optionalDependencies",
        "peerDependencies",
    ] {
        if let Some(entries) = manifest.get(section).and_then(serde_json::Value::as_object) {
            names.extend(entries.keys().cloned());
        }
    }
    names
}

fn config_files(site_path: &Path, kind: OrmKind) -> Vec<String> {
    let def = definition(kind);
    let mut files: Vec<String> = def
        .config_files
        .iter()
        .filter(|relative| site_path.join(relative).is_file())
        .map(|relative| (*relative).to_string())
        .collect();
    if kind == OrmKind::Prisma {
        if let Ok(entries) = std::fs::read_dir(site_path.join("prisma").join("schema")) {
            let mut extra: Vec<String> = entries
                .flatten()
                .filter(|entry| entry.path().is_file())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| name.ends_with(".prisma"))
                .map(|name| format!("prisma/schema/{name}"))
                .collect();
            extra.sort();
            extra.truncate(20);
            files.extend(extra);
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(path, contents).expect("write file");
    }

    #[test]
    fn detects_prisma_and_drizzle_from_manifest_and_config() {
        let tmp = tempfile::tempdir().expect("tempdir");
        write(
            &tmp.path().join("package.json"),
            r#"{"devDependencies":{"prisma":"^8.0.2","drizzle-kit":"^0.31.11"}}"#,
        );
        write(
            &tmp.path().join("prisma/schema.prisma"),
            "datasource db { provider = \"sqlite\" }\n",
        );
        write(
            &tmp.path().join("drizzle.config.ts"),
            "export default {};\n",
        );

        let found = detect_site_orms("site-1", "Shop", tmp.path());
        let kinds: Vec<OrmKind> = found.iter().map(|view| view.kind).collect();
        assert_eq!(kinds, vec![OrmKind::Prisma, OrmKind::Drizzle]);
        let prisma = &found[0];
        assert_eq!(prisma.site_name, "Shop");
        assert!(!prisma.cli_installed);
        assert!(prisma
            .config_files
            .contains(&"prisma/schema.prisma".to_string()));
        assert!(prisma.actions.iter().any(|action| action.id == "generate"));
        let drizzle = &found[1];
        assert!(drizzle
            .config_files
            .contains(&"drizzle.config.ts".to_string()));
        assert!(drizzle
            .actions
            .iter()
            .any(|action| action.id == "push" && action.requires_confirmation));
    }

    #[test]
    fn resolves_project_local_cli_and_rejects_escaped_bin() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let package = tmp.path().join("node_modules/prisma");
        write(
            &package.join("package.json"),
            r#"{"name":"prisma","bin":{"prisma":"./dist/prisma.js"}}"#,
        );
        let script = package.join("dist/prisma.js");
        write(&script, "console.log('ok');\n");

        let resolved = resolve_cli_script(tmp.path(), OrmKind::Prisma).expect("resolve cli");
        assert_eq!(resolved, script.canonicalize().expect("canonical script"));

        write(
            &package.join("package.json"),
            r#"{"name":"prisma","bin":{"prisma":"../escape.js"}}"#,
        );
        let error =
            resolve_cli_script(tmp.path(), OrmKind::Prisma).expect_err("must reject escape");
        assert!(error.contains("escapes"));
    }

    #[test]
    fn action_allowlist_blocks_unknown_actions() {
        assert!(find_action(OrmKind::Prisma, None, "validate").is_some());
        assert!(find_action(OrmKind::Prisma, Some("7.10.1"), "validate").is_some());
        assert!(find_action(OrmKind::Prisma, Some("8.0.2"), "validate").is_none());
        assert!(find_action(OrmKind::Prisma, Some("8.0.2"), "contract-emit").is_some());
        assert!(find_action(OrmKind::Prisma, None, "migrate reset").is_none());
        assert!(find_action(OrmKind::Drizzle, None, "generate").is_some());
        assert!(
            find_action(OrmKind::Drizzle, None, "push")
                .expect("push action")
                .requires_confirmation
        );
        assert!(find_action(OrmKind::TypeOrm, None, "migration:run").is_none());
    }

    #[test]
    fn picks_prisma_actions_from_installed_major_version() {
        let tmp = tempfile::tempdir().expect("tempdir");
        write(
            &tmp.path().join("package.json"),
            r#"{"devDependencies":{"prisma":"^8.0.2"}}"#,
        );
        let package = tmp.path().join("node_modules/prisma");
        write(
            &package.join("package.json"),
            r#"{"name":"prisma","version":"8.0.2","bin":{"prisma":"./dist/prisma.js"}}"#,
        );
        write(&package.join("dist/prisma.js"), "console.log('ok');\n");

        let found = detect_site_orms("site-1", "App", tmp.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].cli_version.as_deref(), Some("8.0.2"));
        assert!(found[0].cli_installed);
        assert!(found[0]
            .actions
            .iter()
            .any(|action| action.id == "contract-emit"));
        assert!(!found[0]
            .actions
            .iter()
            .any(|action| action.id == "validate"));
    }
}
