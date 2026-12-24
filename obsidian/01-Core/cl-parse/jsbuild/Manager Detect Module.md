---
tags: [core, cl-parse, module]
---

# Manager Detect Module

> What tells which package manager a folder uses: its lock files and the `packageManager` field of its `package.json`.

## What it does

A JavaScript folder can use npm, pnpm, Yarn or Bun, and each tool resolves packages differently. This module holds the two small pieces of evidence that tell which one a folder uses: the lock file it contains, and the `packageManager` field of its `package.json`. The scanner uses them to read the right lock file and to name the right test and build commands.

## Source

- `crates/cl-parse/src/jsbuild/manager_detect.rs` — module `cl_parse::jsbuild::manager_detect`

## How it works

`LOCK_FILES` pairs each lock file name with a manager: `pnpm-lock.yaml`, `yarn.lock`, `bun.lock`, `bun.lockb`, `package-lock.json` and `npm-shrinkwrap.json`. The order is the order of the list, and it decides the winner when a folder holds more than one lock file, so pnpm beats Yarn, which beats Bun, which beats npm.

`parse_package_manager` reads a value such as `pnpm@9.1.0+sha512...`. It splits at the first `@`, maps the name (`npm`, `pnpm`, `yarn`, `bun`) to a manager, and takes the major version as the digits before the first dot or plus sign. An unknown name gives `None`. A name with no version gives the manager and no major version.

## Items

- `pub(super) const LOCK_FILES: [(&str, Manager); 6]` — lock files, in the order that decides when a folder holds several.
- `pub(super) fn parse_package_manager(field: &str) -> Option<(Manager, Option<u32>)>` — `pnpm@9.1.0+sha512...` as (manager, major version).

## Depends on

- [[Manager]] — uses `Manager`

## Used by

- [[JsRepo]] — from `manager_of`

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

No test calls these two items by themselves. They are reached through `JsRepo::manager_of`.

A test in `crates/cl-parse/src/jsbuild/tests.rs` holds that a `packageManager` field wins over a lock file of another manager and reaches the folders below it. Lock files of pnpm, Yarn and `bun.lockb` each name their manager.

The pipeline tests in `crates/cl-wiki/tests/pipeline/js_python_units.rs` check the install and build commands the wiki prints. A pnpm workspace (a `pnpm-lock.yaml` and a `packageManager` field of `pnpm@9.1.0`) must print `pnpm install --frozen-lockfile` and `pnpm --filter` commands, and no `npm run`. A Yarn 1 lock file, a Yarn Berry one, a `bun.lock` and a binary `bun.lockb` must print `yarn install --frozen-lockfile`, `yarn install --immutable`, `bun install --frozen-lockfile` and plain `bun install`. The test map tests in `crates/cl-wiki/tests/testmap/js_py.rs` give one test file to a project with no lock file and to projects with each kind, and check the command that runs it: `npx jest`, `yarn jest`, `bun test`, `pnpm run test`.

The health, link, separate-test-file and the C, C++, C# and Go test-map tests, and the pipeline tests on Rust fixtures, have no JavaScript manager evidence.

Left unprotected: the priority when two lock files of different managers lie in one folder with no field, a field with a hash or a prerelease, an unknown manager name, and the choice of npm from its own lock files.

## Gotchas

- The order of `LOCK_FILES` is behavior: moving an entry changes which manager wins in folders that hold several lock files.
- `bun.lockb` is binary and cannot be read here; it only says Bun is used.
- The major version is only a number before the first dot or plus sign, so odd forms give `None` for the version while still giving the manager.
- Which of the two sources wins (field or lock file) is decided by the caller, not here.

## See also

- [[_index]]
- [[cl-parse]]
