---
tags: [core, cw-parse, module]
---

# Lockfile Module

> Readers of the lock files that pin the versions of a JavaScript repository.

## Source

- `crates/cw-parse/src/jsbuild/lockfile.rs` — module `cw_parse::jsbuild::lockfile`

## How it works

1. `JsLock::read` in [[Jsbuild Module]] calls `npm_lock`.
2. `JsLock::read` in [[Jsbuild Module]] calls `pnpm_lock`. `pnpm_lock` calls `pnpm_version`.
3. `JsLock::read` in [[Jsbuild Module]] calls `yarn_lock`.
4. `JsLock::read` in [[Jsbuild Module]] calls `bun_lock`. `bun_lock` calls `parse_jsonc` in [[Jsbuild Module]].

## Items

- `pub(super) fn npm_lock(text: &str) -> Option<BTreeMap<String, String>>` — internal function, returns `Option<BTreeMap<String, String>>`; called by `JsLock::read`.
- `pub(super) fn pnpm_lock(text: &str) -> Option<BTreeMap<String, BTreeMap<String, String>>>` — the importers of `pnpm-lock.yaml` (lockfileVersion '6.0' or '9.0'): the part above `packages:` and `snapshots:`, read by indentation.
- `fn pnpm_version(raw: &str) -> String` — `18.2.0(react@18.2.0)` and `/react@18.2.0` are the version `18.2.0`.
- `pub(super) fn yarn_lock(text: &str) -> Option<BTreeMap<String, String>>` — yarn 1 (`# yarn lockfile v1`) and Berry (`__metadata:` with a version of 4 to 8): each entry lists `name@range` keys and holds a `version`.
- `pub(super) fn bun_lock(text: &str) -> Option<BTreeMap<String, String>>` — `bun.lock`: JSONC with `lockfileVersion` and `packages`, each package an array whose first item is `name@version`.

## Depends on

- [[Jsbuild Module]] — uses `parse_jsonc`

## Used by

- [[Jsbuild Module]] — from `read`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## See also

- [[_index]]
- [[cw-parse]]
