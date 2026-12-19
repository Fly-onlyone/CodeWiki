//! Shared identifiers, hashing, configuration and error types for CodeLore.

pub mod agent_facts;
pub mod agent_projects;
pub mod agents_off;
pub mod auto_explain;
pub mod backend_lock;
pub mod env;
pub mod error;
pub mod hash;
pub mod hook_briefed;
pub mod hook_head;
pub mod hook_log;
pub mod logs;
pub mod model;
pub mod paths;
pub mod proposal_review;
pub mod secret;
pub mod settings;
pub mod vault_meta;

pub use error::{Error, Result};
pub use hash::{normalize_text, sha256_hex, source_hash};
pub use model::*;

/// Crate version, exposed so binaries report one consistent version string.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Whether this is a development build (debug assertions on). A development
/// build keeps its own folders ([`paths::APP_FOLDER`]) and its own name, so
/// that one run from the sources never shares a backend, an index or settings
/// with an installed CodeLore on the same machine.
pub const DEV_BUILD: bool = cfg!(debug_assertions);

/// The name the app shows in its title, its tray icon and its notifications.
pub const APP_NAME: &str = if DEV_BUILD {
    "CodeLore Dev"
} else {
    "CodeLore"
};

/// Folder, relative to a repository root, that holds the generated vault.
pub const VAULT_DIR: &str = "obsidian";

/// Folder inside the vault that holds machine metadata. Never rendered as notes.
pub const MANIFEST_DIR: &str = ".codelore";

/// How many minutes a note listed for a coding agent stays reserved for it.
/// Other agents are not offered the note until this time has passed.
pub const CLAIM_MINUTES: u64 = 30;

/// Request header in which a client of the backend says what it is. Only the
/// MCP bridge sends it; the backend reports when a bridge last called.
pub const CLIENT_HEADER: &str = "x-codelore-client";

/// The name [`CLIENT_HEADER`] had when CodeLore was called CodeWiki. The
/// backend still reads it, from a bridge of an older version; a later
/// release removes it.
pub const LEGACY_CLIENT_HEADER: &str = "x-codewiki-client";

/// What the MCP bridge sends in [`CLIENT_HEADER`].
pub const MCP_CLIENT: &str = "mcp";

/// Where a coverage report is looked for when no path is given, relative to
/// the repository root. The backend reads the first that exists; the app
/// lists them when there is none.
pub const COVERAGE_REPORTS: [&str; 12] = [
    "lcov.info",
    "coverage/lcov.info",
    "target/lcov.info",
    "target/llvm-cov/lcov.info",
    "target/coverage/lcov.info",
    "coverage.xml",
    "cobertura.xml",
    "coverage/cobertura.xml",
    "coverage/cobertura-coverage.xml",
    "target/cobertura.xml",
    "target/llvm-cov/cobertura.xml",
    "target/tarpaulin/cobertura.xml",
];
