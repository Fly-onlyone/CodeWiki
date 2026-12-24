---
tags: [core, cl-parse, module]
---

# Lockfile Module

> Readers of the lock files that pin the versions of a JavaScript repository.

## What it does

A JavaScript repository pins the exact versions of its packages in a lock file. This module reads four kinds of lock file, from npm, pnpm, Yarn and Bun, and turns each into a plain map from package to version. CodeLore uses the map to say which version of an outside package a project really uses, not just the range written in `package.json`.

## Source

- `crates/cl-parse/src/jsbuild/lockfile.rs` — module `cl_parse::jsbuild::lockfile`

## How it works

Each reader takes the file text and returns `None` when the file is not one it understands, so a strange or newer format is ignored rather than guessed.

- `npm_lock` reads JSON with `lockfileVersion` 1 to 3. Entries under `packages` count when their path holds `node_modules/`. Version 1 files list `dependencies` by name, which fill in names not seen yet.
- `pnpm_lock` accepts lockfile versions 6.0 and 9.0. It reads the part above `packages:` and `snapshots:` by indentation and gives versions for each importer (a workspace folder). A project with no `importers` is the importer `.`. `pnpm_version` cuts a value such as `18.2.0(react@18.2.0)` or `/react@18.2.0` down to `18.2.0`.
- `yarn_lock` reads Yarn 1 (marked by `# yarn lockfile v1`) and Berry files (an `__metadata:` block with a version from 4 to 9). Each entry lists one or more `name@range` keys and one version, and every key gets that version.
- `bun_lock` reads `bun.lock` as JSON with comments through `parse_jsonc`, needs `lockfileVersion` of 1 at most, takes the first item of each package array (`name@version`), and skips workspace packages.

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

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`
- and 4 more

```sh
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The readers are reached through `JsLock::read`. A test in `crates/cl-parse/src/jsbuild/tests.rs` feeds each one its own text and asks for pinned versions:

- npm: a version at the root and another in a workspace folder. An unknown `lockfileVersion` gives nothing.
- pnpm: versions per importer, a peer suffix cut off, a file with no `importers`, and version 5.4 refused.
- Yarn: a classic entry with two ranges and a Berry entry. A Berry metadata version of 1 is refused.
- Bun: package versions, no version for a workspace package, and `lockfileVersion` 7 refused.

The tests in `crates/cl-wiki/tests/pipeline/js_python_units.rs` hold the end result through whole scans. A pnpm workspace has a lock file with two importers, and each package's note must show its own range and its own locked version. A Yarn 1 file, a Yarn Berry file and a `bun.lock` each pin one version of `express`, and the note must say it. A binary `bun.lockb` must give no locked version at all.

The test map tests in `crates/cl-wiki/tests/testmap/js_py.rs` put tiny lock files beside a `package.json` and check which command runs a test file. They assert no locked version. The other `cl-wiki` tests (health, links, separate test files, the C, C++, C# and Go test maps, the pipeline on Rust fixtures) scan fixtures with no JavaScript lock file.

Left unprotected: the `dependencies` table of an npm version 1 file, and the pnpm short form `react: 18.2.0`.

## Gotchas

- Unsupported versions return `None` quietly: pnpm other than 6.0 and 9.0, Bun above 1, npm above 3, Yarn Berry outside 4 to 9. The package then has no locked version.
- The pnpm reader is line based, not a YAML parser; it depends on fixed indentation (importers at 2, tables at 4, packages at 6).
- In Yarn, every key of an entry gets the same version, so a range key and its sibling share one answer.
- Bun's key of a package is kept as the map key, not the name.

## See also

- [[_index]]
- [[cl-parse]]
