---
tags: [core, cl-core, module]
---

# Vault Meta Module

> Where a vault keeps its machine metadata: `crate::MANIFEST_DIR`, or the folder a vault made by CodeWiki has, `LEGACY_MANIFEST_DIR`.

## What it does

A vault keeps its machine metadata (the manifest, `notes.jsonl`, the registry and more) in a hidden folder inside `obsidian/`. When the project was called CodeWiki the folder was `.codewiki`; now it is `.codelore`. This module answers which folder a given vault uses, so every reader and writer agrees.

A vault is never moved silently. Its metadata is committed together with the notes, and a rename would show in git as every file deleted and added again. So an old vault keeps `.codewiki` until its owner runs `codelore migrate-vault`.

## Source

- `crates/cl-core/src/vault_meta.rs` — module `cl_core::vault_meta`

## How it works

`dir` looks at the vault folder and returns the new `.codelore` folder if it exists, else the old `.codewiki` folder if it exists, else the new path for a vault that has none yet. With both present, the new one wins. `exists` is true when either is a folder. `NAMES` lists both folder names, the current first, for code that must skip or recognise either.

Callers use `dir` as the base for every metadata file, such as the manifest path, the vault's activity watcher and the search for a vault root. So an old vault is read and written in place.

## Items

- `pub const LEGACY_MANIFEST_DIR: &str` — the meta folder of a vault made when CodeLore was called CodeWiki. Read and written in place; a later release removes it.
- `pub fn dir(vault: &Path) -> PathBuf` — the meta folder of `vault`: `.codelore/` when it exists, else `.codewiki/` when that exists, else `.codelore/` for a new vault.
- `pub fn exists(vault: &Path) -> bool` — whether `vault` holds a meta folder under either name.
- `pub const NAMES: [&str; 2]` — the file names a meta folder may have, the current one first.

## Depends on

- [[cl-core]] — uses `MANIFEST_DIR`

## Used by

- [[Migrate Module]] — from `migrate_with`
- [[Briefing Module]] — from `vault_root`
- [[Manifests Module]] — from `saved_path`
- [[Suites Module]] — from `scripted_tests`
- [[Startup Module]] — from `looks_like_repo`
- [[Activity]] — from `look_at_vault`
- [[VaultMeta]] — from `dir`

## Tested by

3 tests inline in `crates/cl-core/src/vault_meta.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`, `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`
- and 9 more

```sh
cargo test -p cl-core --lib vault_meta::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The tests inside the module promise: a new vault gets `.codelore` and does not yet exist; an old vault keeps `.codewiki`; with both, the new folder is used.

Many other suites run vaults through this module without checking it directly: the briefing tests find a vault root, the explanation tests write and read the registry inside it, the pipeline tests check that a generated vault holds `.codelore/registry.json`, and the server tests list notes and queue proposals. They would break if the folder choice for a new vault were wrong.

The old folder name is also used by `crates/codelore/tests/migrate_vault.rs`, which checks that the `migrate-vault` command renames `.codewiki` to `.codelore` and refuses when both exist. That command moves the folder itself and does not go through `dir`.

Nothing checks a metadata path that is a file instead of a folder.

## Gotchas

- A vault with both folders uses `.codelore` and ignores `.codewiki`; the migration command refuses to run in that case, so nothing is lost.
- Only a directory counts. A plain file named `.codelore` is ignored.
- A later release removes the legacy name; do not add new code that depends on `.codewiki`.

## See also

- [[_index]]
- [[cl-core]]
