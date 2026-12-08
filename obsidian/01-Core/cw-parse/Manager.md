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

- [[Jsbuild Module]] — from `LOCK_FILES`, `PmInfo`, `parse_package_manager`
- [[Pm Module]] — from `in_folder`
- [[JsRepo]] — from `manager_of`

## Tested by

8 tests inline in `crates/cw-parse/src/jsbuild.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/testmap.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-parse --lib jsbuild::
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test testmap
```

## What the tests protect

No test calls `Manager::name` on its own. The enum is reached through the inline test of the package manager in [[Jsbuild Module]], which builds a `JsRepo` and checks which `Manager` it picks:

- A `packageManager` field such as `pnpm@9.1.0` names pnpm for its folder and every folder below it, even where a lock file of another manager lies.
- A classic and a Berry `yarn.lock` both give Yarn, and the install command differs.
- `bun.lockb` and a `bun@` field give Bun.
- A lone `package.json` with nothing else gives npm, with the install command `npm install`.

The `cw-wiki` tests (explanations, health, pipeline and test map) scan JavaScript workspaces and check the written commands and notes, so a wrong manager would show as a wrong install or run command there.

Left unprotected: the order of `LOCK_FILES` when a folder holds several lock files is not pinned by a test. The word `name` returns for each manager is only seen through commands. Bun's text lock `bun.lock` is read in a lock test, but `bun.lockb` being unread is only partly checked. A `pnpm-workspace.yaml` that names pnpm with no field and no lock file has no test that I found.

## Gotchas

- Both `bun.lock` and `bun.lockb` map to Bun, but only the text form `bun.lock` is read.
- The order of `LOCK_FILES` decides when a folder holds several lock files: pnpm, then Yarn, then Bun, then npm.

## See also

- [[_index]]
- [[Jsbuild Module]]
