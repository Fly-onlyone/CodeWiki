---
tags: [core, cw-parse]
---

# Manager

> `Manager` enum defined in `cw_parse::jsbuild` with 1 methods.

## What it does

`Manager` names the JavaScript package manager of a folder: npm, pnpm, Yarn or Bun. [[JsRepo]] decides which one applies, and other code uses the answer to build install and run commands.

## Source

- `crates/cw-parse/src/jsbuild.rs` — definition of `Manager`

## How it works

`name` returns the command word: `npm`, `pnpm`, `yarn` or `bun`. The value comes from `parse_package_manager` (the `packageManager` field of `package.json`, such as `pnpm@9.1.0`), from the lock file found by the `LOCK_FILES` table, or from a `pnpm-workspace.yaml`. If none says anything, npm is used. The `PmInfo` struct in [[Jsbuild Module]] pairs the manager with its lock file and install folder.

## Items

Declared as `pub enum Manager`.

Members:

- `pub fn name(self) -> &'static str` — public method, returns `&'static str`.

## Used by

- [[Manager Detect Module]] — from `LOCK_FILES`, `parse_package_manager`
- [[Jsbuild Module]] — from `PmInfo`
- [[Pm Module]] — from `in_folder`
- [[JsRepo]] — from `manager_of`

## Tested by

10 tests inline in `crates/cw-parse/src/jsbuild.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-parse --lib jsbuild::tests::
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

No test calls `Manager::name` on its own. The enum is reached through the tests in `crates/cw-parse/src/jsbuild/tests.rs`, which build a `JsRepo` and check which `Manager` it picks:

- A `packageManager` field such as `pnpm@9.1.0` names pnpm for its folder and every folder below it, even where a lock file of another manager lies.
- A classic and a Berry `yarn.lock` both give Yarn, and the install command differs.
- A `bun.lockb` and a `bun@` field give Bun, and the binary `bun.lockb` is not read as a lock.
- A lone `package.json` with nothing else gives npm, with the install command `npm install`.

The `cw-wiki` pipeline tests build a pnpm workspace, Yarn classic and Berry projects and a Bun project, and check that the written operations note holds the commands of each manager. The test-map test in `crates/cw-wiki/tests/testmap/js_py.rs` checks that each manager runs a test file its own way (`npx`, `yarn`, `bun test`, `pnpm --filter`, and `pnpm run test` for a runner it does not know). A wrong manager would show there as a wrong command. The fixtures of `crates/cw-wiki/tests/testmap.rs` for Rust, C#, Go, JVM and C++ and the health and explanation tests say nothing about managers.

Left unprotected: no test pins the word `name` returns for each manager apart from through those commands. A `pnpm-workspace.yaml` that names pnpm with no field and no lock file is the least covered path; I found no test that checks it alone.

## Gotchas

- Both `bun.lock` and `bun.lockb` map to Bun, but only the text form `bun.lock` is read. A `bun.lockb` names Bun and is then dropped as a lock, so the folder has no lock file.
- The order of `LOCK_FILES` decides when a folder holds several lock files: pnpm, then Yarn, then Bun, then npm.
- A `packageManager` field wins over any lock file. When it is set, only lock files of that manager are looked for.

## See also

- [[_index]]
- [[Jsbuild Module]]
