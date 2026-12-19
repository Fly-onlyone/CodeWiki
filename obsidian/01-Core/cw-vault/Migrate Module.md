---
tags: [core, cw-vault, module]
---

# Migrate Module

> `codelore migrate-vault`: rename a vault's meta folder from the name it had under CodeWiki (`LEGACY_MANIFEST_DIR`) to `MANIFEST_DIR`.

## What it does

This module does the rename behind `codelore migrate-vault`. A vault made by CodeWiki keeps its metadata in `.codewiki`; CodeLore uses `.codelore`. Nothing renames the folder by itself: it is committed with the notes, so its owner chooses when the rename lands in git. This function is what the owner runs when they decide.

## Source

- `crates/cw-vault/src/migrate.rs` — module `cw_vault::migrate`

## How it works

`migrate` calls `migrate_with` with the real file rename. `migrate_with` checks which of the two folders exist and answers one of four ways:

- both exist: an error that names both paths and tells the owner to keep the one with the wiki's metadata, remove the other and run again; nothing is changed;
- only the new one: `AlreadyNew`;
- neither: `NoVault`;
- only the old one: it renames it to the new name and answers `Moved` with both paths. A failed rename is an error that says to stop CodeLore and try again.

The rename function is a parameter so a test can make it fail.

## Items

- `pub enum Migrated` — what `migrate` did.
- `pub fn migrate(vault: &Path) -> Result<Migrated>` — rename the meta folder of `vault` from `.codewiki` to `.codelore`. Refuses when both exist, and when the rename fails.
- `migrate_with` — private function, returns `Result<Migrated>`; called by `migrate`.

## Depends on

- [[cw-core]] — uses `MANIFEST_DIR`
- [[Error Module]] — uses `Result`
- [[Vault Meta Module]] — uses `LEGACY_MANIFEST_DIR`
- [[Error]] — uses `invalid`

## Used by

- [[Vault Module]] — from `migrate_vault`

## Tested by

4 tests inline in `crates/cw-vault/src/migrate.rs`.

```sh
cargo test -p cw-vault --lib migrate::
```

## What the tests protect

The tests promise: an old vault is renamed whole, with its subfolders, and is then read from the new folder; running again answers that nothing is left to do; with both folders the command refuses and leaves both untouched; a failed rename says to stop CodeLore and keeps the old folder; a folder with no vault has nothing to rename. The `codelore` command test checks the command line end to end. Not tested: a rename that fails halfway, or paths that are files instead of folders (the check uses `exists`, which is true for files too).

## Gotchas

- The rename is a git change: commit it together with the notes.
- A running CodeLore backend may hold files open on Windows, which is why a failure asks the user to stop it first.
- Both folders existing is never merged for the user; they must choose by hand.

## See also

- [[_index]]
- [[cw-vault]]
