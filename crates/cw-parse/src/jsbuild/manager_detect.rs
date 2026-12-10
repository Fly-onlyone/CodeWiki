//! What tells which package manager a folder uses: its lock files and the
//! `packageManager` field of its `package.json`.

use super::Manager;

/// Lock files, in the order that decides when a folder holds several.
pub(super) const LOCK_FILES: [(&str, Manager); 6] = [
    ("pnpm-lock.yaml", Manager::Pnpm),
    ("yarn.lock", Manager::Yarn),
    ("bun.lock", Manager::Bun),
    ("bun.lockb", Manager::Bun),
    ("package-lock.json", Manager::Npm),
    ("npm-shrinkwrap.json", Manager::Npm),
];

/// `pnpm@9.1.0+sha512...` as (manager, major version).
pub(super) fn parse_package_manager(field: &str) -> Option<(Manager, Option<u32>)> {
    let (name, version) = field.split_once('@').unwrap_or((field, ""));
    let manager = match name {
        "npm" => Manager::Npm,
        "pnpm" => Manager::Pnpm,
        "yarn" => Manager::Yarn,
        "bun" => Manager::Bun,
        _ => return None,
    };
    let major = version
        .split(['.', '+'])
        .next()
        .and_then(|major| major.parse().ok());
    Some((manager, major))
}
