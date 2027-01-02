---
tags: [core, cl-parse]
---

# Manager

> `Manager` names the JavaScript package manager of a folder: npm, pnpm, Yarn or Bun.

## What it does

`Manager` names the JavaScript package manager of a folder: npm, pnpm, Yarn or Bun. [[JsRepo]] decides which one applies, and other code uses the answer to build install and run commands.

## Source

- `crates/cl-parse/src/jsbuild.rs` — definition of `Manager`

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

10 tests in `crates/cl-parse/src/jsbuild/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`
- and 4 more

```sh
cargo test -p cl-parse --lib jsbuild::tests::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

No test calls `Manager::name` on its own. The enum is reached through the tests in `crates/cl-parse/src/jsbuild/tests.rs`, which build a `JsRepo` and check which `Manager` it picks:

- A `packageManager` field such as `pnpm@9.1.0` names pnpm for its folder and every folder below it, even where a lock file of another manager lies.
- A classic and a Berry `yarn.lock` both give Yarn, and the install command differs.
- A `bun@` field with a `bun.lockb` gives Bun, and the binary `bun.lockb` is not kept as a lock.
- A lone `package.json` with nothing else gives npm, with the install command `npm install`.

The wiki pipeline tests build a pnpm workspace, Yarn classic and Berry projects and a Bun project, and check that the written operations note holds the commands of each manager. The test-map tests in `crates/cl-wiki/tests/testmap/js_py.rs` check that each manager runs a test file its own way (`npx`, `yarn`, `bun test`, `pnpm --filter`, and `pnpm run test` for a runner it does not know). A wrong manager would show there as a wrong command. The Rust, C#, Go, JVM and C++ fixtures of the test map, and the health, link and explanation tests, say nothing about managers.

Left unprotected: the word `name` returns for each manager is checked only through those commands. A `pnpm-workspace.yaml` that names pnpm with no field and no lock file, and the order in which a folder with several lock files is read, have no test.

## Gotchas

- Both `bun.lock` and `bun.lockb` map to Bun, but only the text form `bun.lock` is read. A `bun.lockb` names Bun and is then dropped as a lock, so the folder has no lock file.
- The order of `LOCK_FILES` decides when a folder holds several lock files: pnpm, then Yarn, then Bun, then npm.
- A `packageManager` field wins over any lock file. When it is set, only lock files of that manager are looked for.

## See also

- [[_index]]
- [[Jsbuild Module]]
