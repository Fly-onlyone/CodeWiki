---
tags: [core, cw-parse, module]
---

# Manager Detect Module

> What tells which package manager a folder uses: its lock files and the `packageManager` field of its `package.json`.

## What it does

A JavaScript folder can use npm, pnpm, Yarn or Bun, and each tool resolves packages differently. This module holds the two small pieces of evidence that tell which one a folder uses: the lock file it contains, and the `packageManager` field of its `package.json`. The scanner uses them to read the right lock file and to name the right test and build commands.

## Source

- `crates/cw-parse/src/jsbuild/manager_detect.rs` — module `cw_parse::jsbuild::manager_detect`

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

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

No test reaches these two items by themselves. The `cw-wiki` pipeline tests build JavaScript repositories with lock files and `package.json` files and check the resulting notes, so they would notice if a manager was clearly wrong.

The nearest check is in `crates/cw-wiki/tests/testmap/js_py.rs`. One test gives the same test file to a project with no lock file, with a Yarn 1 lock file, with a Yarn Berry one, with `bun.lock` and with `pnpm-lock.yaml`, and checks the command that runs it: `npx jest`, `yarn jest`, `bun test`, `pnpm run test`. A pnpm workspace test also checks the `pnpm --filter` form. These tests hold that the lock file chooses the tool, without naming this module.

The health, test files and the C, C++, C# and Go test-map tests scan fixtures with no JavaScript manager evidence, so they only run the scan past this code. Nothing checks the priority when two lock files exist, a `packageManager` field with a hash or a prerelease, or the binary `bun.lockb`.

## Gotchas

- The order of `LOCK_FILES` is behavior: moving an entry changes which manager wins in folders that hold several lock files.
- `bun.lockb` is binary and cannot be read here; it only says Bun is used.
- The major version is only a number before the first dot or plus sign, so odd forms give `None` for the version while still giving the manager.
- Which of the two sources wins (field or lock file) is decided by the caller, not here.

## See also

- [[_index]]
- [[cw-parse]]
