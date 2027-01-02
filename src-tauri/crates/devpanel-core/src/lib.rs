//! Core domain types, SQLite persistence, application paths, and error definitions.

pub mod clone;
pub mod db;
pub mod env;
pub mod error;
pub mod models;
pub mod orm;
pub mod paths;
pub mod profile;
pub mod snapshot;
pub mod validate;
pub mod webhook;

pub use clone::{detect_document_root, slugify, validate_git_url};
pub use db::AppDatabase;
pub use env::{
    is_valid_env_key, is_valid_env_value, merge_env_file, replace_file_safely, write_env_file,
    EnvFile, EnvLine,
};
pub use error::{CoreError, IpcError};
pub use models::*;
pub use orm::{
    detect_site_orms, detect_site_orms_with_global, find_action, global_orms, seed_script,
    ActionSpec, CliSource, GlobalOrmCli, OrmAction, OrmCommandOutput, OrmKind, SiteOrm,
};
pub use paths::AppPaths;
pub use profile::{
    EnvironmentProfile, ProfileImportSummary, ProfileRoute, ProfileRuntime, ProfileSite,
    PROFILE_FILE_NAME,
};
pub use snapshot::{create_site_zip, new_snapshot_id, restore_site_zip, SnapshotSummary};
pub use validate::{is_valid_local_domain, is_valid_proxy_upstream};
pub use webhook::{
    parse_webhook_request, ParsedWebhook, WebhookParseError, WebhookParseOutcome, MAX_BODY_BYTES,
    MAX_HEADER_BYTES,
};
