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

/// All supported ORM kinds in display order.
pub const ALL_ORM_KINDS: [OrmKind; 6] = [
    OrmKind::Prisma,
    OrmKind::Drizzle,
    OrmKind::TypeOrm,
    OrmKind::Sequelize,
    OrmKind::MikroOrm,
    OrmKind::Knex,
];

/// Where a resolved ORM CLI script came from.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CliSource {
    /// Installed in the site's own `node_modules`.
    Project,
    /// Installed in OpenDEV's managed global ORM prefix.
    Global,
}

/// A globally installed ORM CLI managed under OpenDEV's data directory.
#[derive(Debug, Clone, Serialize, Deserialize, Type, PartialEq, Eq)]
pub struct GlobalOrmCli {
    /// ORM CLI kind.
    pub kind: OrmKind,
    /// npm package name installed globally.
    pub package: String,
    /// Whether the package exists in the managed global prefix.
    pub installed: bool,
    /// Installed package version, when readable.
    pub version: Option<String>,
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
    /// Installed CLI version, from the project or global prefix.
    pub cli_version: Option<String>,
    /// Whether a project-local or global CLI package is available.
    pub cli_installed: bool,
    /// Whether the CLI was resolved from the project or global prefix.
    pub cli_source: Option<CliSource>,
    /// Detected schema or config files relative to the project folder.
    pub config_files: Vec<String>,
    /// Detected seed package script name (`db:seed` or `seed`), when present.
    pub seed_script: Option<String>,
    /// Whether the project has a seed script and a Faker dependency.
    pub faker_seeding: bool,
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
        id: "schema-diff",
        label: "Schema diff (SQL)",
        description: "Preview SQL that brings the database in line with the Prisma schema.",
        args: &[
            "migrate",
            "diff",
            "--from-config-datasource",
            "--to-schema-datamodel",
            "{prisma_schema}",
            "--script",
        ],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migrate-deploy",
        label: "Apply migrations",
        description: "Apply pending Prisma migrations to the database.",
        args: &["migrate", "deploy"],
        requires_confirmation: true,
    },
    ActionSpec {
        id: "db-seed",
        label: "Seed database",
        description: "Run the Prisma seed command configured for this project.",
        args: &["db", "seed"],
        requires_confirmation: true,
    },
];

static PRISMA7_ACTIONS: &[ActionSpec] = &[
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
        id: "schema-diff",
        label: "Schema diff (SQL)",
        description: "Preview SQL that brings the database in line with the Prisma schema.",
        args: &[
            "migrate",
            "diff",
            "--from-config-datasource",
            "--to-schema",
            "{prisma_schema}",
            "--script",
        ],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migrate-deploy",
        label: "Apply migrations",
        description: "Apply pending Prisma migrations to the database.",
        args: &["migrate", "deploy"],
        requires_confirmation: true,
    },
    ActionSpec {
        id: "db-seed",
        label: "Seed database",
        description: "Run the Prisma seed command configured for this project.",
        args: &["db", "seed"],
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
        id: "db-verify",
        label: "Verify database",
        description: "Check whether the database contract signature and schema match.",
        args: &["db", "verify"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "schema-diff",
        label: "Schema diff (dry run)",
        description:
            "Preview Prisma 8 operations that would bring the database in line with the contract.",
        args: &["db", "update", "--dry-run"],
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
        id: "export",
        label: "Schema SQL diff",
        description: "Print SQL from an empty state to the current Drizzle schema.",
        args: &["export"],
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

static TYPEORM_ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: "schema-diff",
        label: "Schema diff (SQL)",
        description: "Show SQL TypeORM would run to synchronize entities with the database.",
        args: &["schema:log", "-d", "{data_source}"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migration-status",
        label: "Migration status",
        description: "Show which TypeORM migrations have been run.",
        args: &["migration:show", "-d", "{data_source}"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migration-run",
        label: "Apply migrations",
        description: "Run pending TypeORM migrations.",
        args: &["migration:run", "-d", "{data_source}"],
        requires_confirmation: true,
    },
];

static SEQUELIZE_ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: "migrate-status",
        label: "Migration status",
        description: "List Sequelize migrations and whether they have been run.",
        args: &["db:migrate:status"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migrate",
        label: "Apply migrations",
        description: "Run pending Sequelize migrations.",
        args: &["db:migrate"],
        requires_confirmation: true,
    },
    ActionSpec {
        id: "seed-all",
        label: "Run seeders",
        description: "Run every Sequelize seeder.",
        args: &["db:seed:all"],
        requires_confirmation: true,
    },
];

static MIKRO_ORM_ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: "schema-diff",
        label: "Schema diff (SQL)",
        description: "Dump the SQL MikroORM would run to synchronize the schema.",
        args: &["schema:update", "--dump"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migration-pending",
        label: "Pending migrations",
        description: "List pending MikroORM migrations.",
        args: &["migration:pending"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migration-create",
        label: "Create migration",
        description: "Create a new migration from the current schema diff.",
        args: &["migration:create"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migration-up",
        label: "Apply migrations",
        description: "Run pending MikroORM migrations.",
        args: &["migration:up"],
        requires_confirmation: true,
    },
    ActionSpec {
        id: "seeder-run",
        label: "Run seeders",
        description: "Seed the database using the configured MikroORM seeder class.",
        args: &["seeder:run"],
        requires_confirmation: true,
    },
];

static KNEX_ACTIONS: &[ActionSpec] = &[
    ActionSpec {
        id: "migrate-status",
        label: "Migration status",
        description: "List Knex migrations and whether they have been run.",
        args: &["migrate:status"],
        requires_confirmation: false,
    },
    ActionSpec {
        id: "migrate-latest",
        label: "Apply migrations",
        description: "Run all pending Knex migrations.",
        args: &["migrate:latest"],
        requires_confirmation: true,
    },
    ActionSpec {
        id: "seed-run",
        label: "Run seeders",
        description: "Run Knex seed files.",
        args: &["seed:run"],
        requires_confirmation: true,
    },
];

static RUN_SEED_ACTION: ActionSpec = ActionSpec {
    id: "run-seed",
    label: "Run seed script",
    description: "Run the project's db:seed or seed npm script.",
    args: &[],
    requires_confirmation: true,
};

fn action_specs(kind: OrmKind, cli_version: Option<&str>) -> &'static [ActionSpec] {
    match kind {
        OrmKind::Prisma => match cli_version.and_then(version_major) {
            Some(major) if major >= 8 => PRISMA8_ACTIONS,
            Some(7) => PRISMA7_ACTIONS,
            _ => PRISMA_ACTIONS,
        },
        OrmKind::Drizzle => DRIZZLE_ACTIONS,
        OrmKind::TypeOrm => TYPEORM_ACTIONS,
        OrmKind::Sequelize => SEQUELIZE_ACTIONS,
        OrmKind::MikroOrm => MIKRO_ORM_ACTIONS,
        OrmKind::Knex => KNEX_ACTIONS,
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
    if action_id == RUN_SEED_ACTION.id {
        return Some(&RUN_SEED_ACTION);
    }
    action_specs(kind, cli_version)
        .iter()
        .find(|spec| spec.id == action_id)
}

/// List allow-listed actions for an ORM and CLI version.
#[must_use]
pub fn orm_actions(kind: OrmKind, cli_version: Option<&str>) -> Vec<OrmAction> {
    action_specs(kind, cli_version)
        .iter()
        .map(to_action)
        .collect()
}

fn to_action(spec: &ActionSpec) -> OrmAction {
    OrmAction {
        id: spec.id.to_string(),
        label: spec.label.to_string(),
        description: spec.description.to_string(),
        requires_confirmation: spec.requires_confirmation,
    }
}

fn actions_for_site(
    kind: OrmKind,
    cli_version: Option<&str>,
    site_path: &Path,
    has_seed_script: bool,
) -> Vec<OrmAction> {
    let mut actions: Vec<OrmAction> = action_specs(kind, cli_version)
        .iter()
        .filter(|spec| {
            if kind == OrmKind::TypeOrm && spec.args.contains(&"{data_source}") {
                typeorm_data_source(site_path).is_some()
            } else {
                true
            }
        })
        .map(to_action)
        .collect();
    if has_seed_script {
        actions.push(to_action(&RUN_SEED_ACTION));
    }
    actions
}

/// Resolve fixed action arguments, replacing the small set of known placeholders.
pub fn resolve_action_args(spec: &ActionSpec, site_path: &Path) -> Result<Vec<String>, String> {
    spec.args
        .iter()
        .map(|arg| match *arg {
            "{prisma_schema}" => Ok(prisma_schema_ref(site_path)),
            "{data_source}" => typeorm_data_source(site_path)
                .ok_or_else(|| "no TypeORM DataSource file was found in this project".to_string()),
            other => Ok(other.to_string()),
        })
        .collect()
}

fn prisma_schema_ref(site_path: &Path) -> String {
    if site_path.join("prisma").join("schema.prisma").is_file() {
        return "prisma/schema.prisma".to_string();
    }
    if site_path.join("prisma").join("schema").is_dir() {
        return "prisma/schema".to_string();
    }
    for candidate in definition(OrmKind::Prisma).config_files {
        if candidate.ends_with(".prisma") && site_path.join(candidate).is_file() {
            return (*candidate).to_string();
        }
    }
    "prisma/schema.prisma".to_string()
}

fn typeorm_data_source(site_path: &Path) -> Option<String> {
    [
        "src/data-source.ts",
        "src/data-source.js",
        "data-source.ts",
        "data-source.js",
        "dist/data-source.js",
    ]
    .into_iter()
    .find(|candidate| site_path.join(candidate).is_file())
    .map(ToString::to_string)
}

/// Detect the project's seed package script, preferring `db:seed`.
#[must_use]
pub fn seed_script(site_path: &Path) -> Option<String> {
    let manifest_path = site_path.join("package.json");
    let metadata = std::fs::metadata(&manifest_path).ok()?;
    if !metadata.is_file() || metadata.len() > 2 * 1024 * 1024 {
        return None;
    }
    let raw = std::fs::read_to_string(manifest_path).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let scripts = manifest.get("scripts")?.as_object()?;
    ["db:seed", "seed"].into_iter().find_map(|name| {
        scripts
            .get(name)
            .and_then(serde_json::Value::as_str)
            .filter(|command| !command.trim().is_empty())
            .map(|_| name.to_string())
    })
}

fn faker_installed(site_path: &Path) -> bool {
    let packages = declared_packages(site_path);
    packages.contains("@faker-js/faker") || packages.contains("faker")
}

/// Detect all supported ORMs in a project folder.
#[must_use]
pub fn detect_site_orms(site_id: &str, site_name: &str, site_path: &Path) -> Vec<SiteOrm> {
    detect_site_orms_with_global(site_id, site_name, site_path, None)
}

/// Detect supported ORMs, falling back to OpenDEV's managed global ORM prefix.
#[must_use]
pub fn detect_site_orms_with_global(
    site_id: &str,
    site_name: &str,
    site_path: &Path,
    global_prefix: Option<&Path>,
) -> Vec<SiteOrm> {
    let packages = declared_packages(site_path);
    let mut found = Vec::new();
    for kind in ALL_ORM_KINDS {
        let def = definition(kind);
        let config_files = config_files(site_path, kind);
        let declared = def
            .dependency_markers
            .iter()
            .any(|marker| packages.contains(*marker));
        if !declared && config_files.is_empty() {
            continue;
        }
        let seed = seed_script(site_path);
        let mut cli_version = cli_version(site_path, kind);
        let mut cli_source = None;
        let mut cli_installed = false;
        if resolve_cli_script(site_path, kind).is_ok() {
            cli_installed = true;
            cli_source = Some(CliSource::Project);
        } else if let Some(prefix) = global_prefix {
            if resolve_global_cli_script(prefix, kind).is_ok() {
                cli_installed = true;
                cli_source = Some(CliSource::Global);
                cli_version = global_cli_version(prefix, kind);
            }
        }
        let faker_seeding = seed.is_some() && faker_installed(site_path);
        found.push(SiteOrm {
            site_id: site_id.to_string(),
            site_name: site_name.to_string(),
            site_path: site_path.to_string_lossy().to_string(),
            kind,
            cli_installed,
            cli_version: cli_version.clone(),
            cli_source,
            config_files,
            seed_script: seed.clone(),
            faker_seeding,
            actions: actions_for_site(kind, cli_version.as_deref(), site_path, seed.is_some()),
        });
    }
    found
}

/// npm package name for an ORM CLI.
#[must_use]
pub fn package_name(kind: OrmKind) -> &'static str {
    definition(kind).package
}

/// Directory where a globally installed ORM package lives under OpenDEV's prefix.
#[must_use]
pub fn global_package_dir(global_prefix: &Path, kind: OrmKind) -> PathBuf {
    let modules = if cfg!(windows) {
        global_prefix.join("node_modules")
    } else {
        global_prefix.join("lib").join("node_modules")
    };
    modules.join(definition(kind).package)
}

/// Read the installed project-local CLI package version, when present.
#[must_use]
pub fn cli_version(site_path: &Path, kind: OrmKind) -> Option<String> {
    package_version(
        &site_path
            .join("node_modules")
            .join(definition(kind).package),
    )
}

/// Read the managed global CLI package version, when present.
#[must_use]
pub fn global_cli_version(global_prefix: &Path, kind: OrmKind) -> Option<String> {
    package_version(&global_package_dir(global_prefix, kind))
}

fn package_version(package_dir: &Path) -> Option<String> {
    let raw = std::fs::read_to_string(package_dir.join("package.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&raw).ok()?;
    manifest
        .get("version")
        .and_then(serde_json::Value::as_str)
        .map(ToString::to_string)
}

/// List globally installed ORM CLIs in the managed prefix.
#[must_use]
pub fn global_orms(global_prefix: &Path) -> Vec<GlobalOrmCli> {
    ALL_ORM_KINDS
        .into_iter()
        .map(|kind| {
            let package_dir = global_package_dir(global_prefix, kind);
            let installed = package_dir.join("package.json").is_file();
            GlobalOrmCli {
                kind,
                package: package_name(kind).to_string(),
                installed,
                version: if installed {
                    package_version(&package_dir)
                } else {
                    None
                },
            }
        })
        .collect()
}

/// Resolve the project-local CLI script for an ORM from its `package.json` bin entry.
pub fn resolve_cli_script(site_path: &Path, kind: OrmKind) -> Result<PathBuf, String> {
    let def = definition(kind);
    let package_dir = site_path.join("node_modules").join(def.package);
    resolve_package_cli(&package_dir, def.package, def.bin_key).map_err(|error| {
        if package_dir.join("package.json").is_file() {
            error
        } else {
            format!(
                "{} is not installed in this project's node_modules; run your package manager's install first",
                def.package
            )
        }
    })
}

/// Resolve the managed global CLI script for an ORM from the app-data prefix.
pub fn resolve_global_cli_script(global_prefix: &Path, kind: OrmKind) -> Result<PathBuf, String> {
    let def = definition(kind);
    let package_dir = global_package_dir(global_prefix, kind);
    resolve_package_cli(&package_dir, def.package, def.bin_key).map_err(|error| {
        if package_dir.join("package.json").is_file() {
            error
        } else {
            format!(
                "{} is not installed in OpenDEV's global ORM tools",
                def.package
            )
        }
    })
}

fn resolve_package_cli(
    package_dir: &Path,
    package: &str,
    bin_key: &str,
) -> Result<PathBuf, String> {
    let manifest_path = package_dir.join("package.json");
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|_| format!("{package} is not installed"))?;
    let manifest: serde_json::Value = serde_json::from_str(&raw)
        .map_err(|error| format!("invalid {package} package.json: {error}"))?;
    let relative_raw = match manifest.get("bin") {
        Some(serde_json::Value::String(path)) => Some(path.as_str()),
        Some(serde_json::Value::Object(entries)) => entries
            .get(bin_key)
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
    .ok_or_else(|| format!("{package} does not declare a {bin_key} CLI binary"))?;

    let relative = Path::new(relative_raw);
    if relative.is_absolute()
        || relative.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!("{package} CLI path escapes its package directory"));
    }
    let script = package_dir.join(relative);
    let canonical_package = package_dir
        .canonicalize()
        .map_err(|error| format!("cannot resolve {package} package directory: {error}"))?;
    let canonical_script = script
        .canonicalize()
        .map_err(|error| format!("cannot resolve {package} CLI script: {error}"))?;
    if !canonical_script.starts_with(&canonical_package) || !canonical_script.is_file() {
        return Err(format!("{package} CLI script is outside its package"));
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
        assert!(prisma
            .actions
            .iter()
            .any(|action| action.id == "schema-diff"));
        assert!(prisma.cli_source.is_none());
        assert!(prisma.seed_script.is_none());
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
        assert!(find_action(OrmKind::TypeOrm, None, "migration-run").is_some());
        assert!(find_action(OrmKind::TypeOrm, None, "migration:run").is_none());
        assert!(find_action(OrmKind::Sequelize, None, "seed-all").is_some());
        assert!(find_action(OrmKind::MikroOrm, None, "schema-diff").is_some());
        assert!(find_action(OrmKind::Knex, None, "seed-run").is_some());
        assert!(find_action(OrmKind::Knex, None, "run-seed").is_some());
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

    #[test]
    fn prisma_7_uses_new_schema_diff_flag_and_prisma_6_uses_legacy_flag() {
        let tmp = tempfile::tempdir().expect("tempdir");
        write(
            &tmp.path().join("prisma/schema.prisma"),
            "datasource db {}\n",
        );
        write(
            &tmp.path().join("package.json"),
            r#"{"devDependencies":{"prisma":"^7.10.1"}}"#,
        );
        let package = tmp.path().join("node_modules/prisma");
        write(
            &package.join("package.json"),
            r#"{"name":"prisma","version":"7.10.1","bin":{"prisma":"./dist/prisma.js"}}"#,
        );
        write(&package.join("dist/prisma.js"), "console.log('ok');\n");

        let found = detect_site_orms("site-1", "App", tmp.path());
        let spec = find_action(
            OrmKind::Prisma,
            found[0].cli_version.as_deref(),
            "schema-diff",
        )
        .expect("schema diff");
        let args = resolve_action_args(spec, tmp.path()).expect("resolve args");
        assert!(args.contains(&"--to-schema".to_string()));
        assert!(args.contains(&"prisma/schema.prisma".to_string()));
        assert!(!args.contains(&"--to-schema-datamodel".to_string()));

        let legacy = find_action(OrmKind::Prisma, Some("6.19.0"), "schema-diff")
            .expect("legacy schema diff");
        let legacy_args = resolve_action_args(legacy, tmp.path()).expect("legacy args");
        assert!(legacy_args.contains(&"--to-schema-datamodel".to_string()));

        let modern = find_action(OrmKind::Prisma, Some("8.0.2"), "schema-diff")
            .expect("prisma 8 schema diff");
        assert_eq!(modern.args, &["db", "update", "--dry-run"]);
    }

    #[test]
    fn resolves_typeorm_data_source_placeholder() {
        let tmp = tempfile::tempdir().expect("tempdir");
        write(
            &tmp.path().join("package.json"),
            r#"{"dependencies":{"typeorm":"^0.3.27"}}"#,
        );
        let without_source = detect_site_orms("site-1", "App", tmp.path());
        assert_eq!(without_source.len(), 1);
        assert!(without_source[0].actions.is_empty());

        write(
            &tmp.path().join("src/data-source.ts"),
            "export default {};\n",
        );
        let found = detect_site_orms("site-1", "App", tmp.path());
        assert!(found[0]
            .actions
            .iter()
            .any(|action| action.id == "schema-diff"));
        let spec = find_action(OrmKind::TypeOrm, None, "schema-diff").expect("schema diff");
        let args = resolve_action_args(spec, tmp.path()).expect("args");
        assert!(args.contains(&"src/data-source.ts".to_string()));
    }

    #[test]
    fn detects_seed_script_and_faker_dependency() {
        let tmp = tempfile::tempdir().expect("tempdir");
        write(
            &tmp.path().join("package.json"),
            r#"{"scripts":{"db:seed":"node seed.mjs"},"dependencies":{"drizzle-orm":"^0.45.4"},"devDependencies":{"drizzle-kit":"^0.31.11","@faker-js/faker":"^10.1.0"}}"#,
        );
        write(
            &tmp.path().join("drizzle.config.ts"),
            "export default {};\n",
        );
        let found = detect_site_orms("site-1", "Shop", tmp.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].seed_script.as_deref(), Some("db:seed"));
        assert!(found[0].faker_seeding);
        assert!(found[0]
            .actions
            .iter()
            .any(|action| action.id == "run-seed" && action.requires_confirmation));
        assert_eq!(seed_script(tmp.path()).as_deref(), Some("db:seed"));
    }

    #[test]
    fn uses_global_cli_when_project_local_cli_is_missing() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let prefix = tempfile::tempdir().expect("prefix");
        write(
            &tmp.path().join("package.json"),
            r#"{"devDependencies":{"prisma":"^7.10.1"}}"#,
        );
        write(
            &tmp.path().join("prisma/schema.prisma"),
            "datasource db {}\n",
        );
        let package = global_package_dir(prefix.path(), OrmKind::Prisma);
        write(
            &package.join("package.json"),
            r#"{"name":"prisma","version":"7.10.1","bin":{"prisma":"./dist/prisma.js"}}"#,
        );
        write(&package.join("dist/prisma.js"), "console.log('ok');\n");

        let found = detect_site_orms_with_global("site-1", "App", tmp.path(), Some(prefix.path()));
        assert_eq!(found.len(), 1);
        assert!(found[0].cli_installed);
        assert_eq!(found[0].cli_source, Some(CliSource::Global));
        assert_eq!(found[0].cli_version.as_deref(), Some("7.10.1"));
        assert!(found[0]
            .actions
            .iter()
            .any(|action| action.id == "schema-diff"));

        let globals = global_orms(prefix.path());
        assert_eq!(globals.len(), 6);
        let prisma = globals
            .iter()
            .find(|entry| entry.kind == OrmKind::Prisma)
            .expect("prisma global");
        assert!(prisma.installed);
        assert_eq!(prisma.version.as_deref(), Some("7.10.1"));
        assert!(
            !globals
                .iter()
                .find(|entry| entry.kind == OrmKind::Knex)
                .expect("knex global")
                .installed
        );
    }
}
