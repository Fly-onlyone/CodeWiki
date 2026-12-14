---
tags: [core, cw-parse]
---

# JsRepo

> Everything a repository's JavaScript build files say, read once.

## What it does

`JsRepo` reads every JavaScript build file of a repository once and then answers questions. Which packages exist? Which belong to a workspace? Which package manager does a folder use? Which file does an import such as `@/store/cart` or `@acme/ui` name? Nothing is run: files are read as data through a `read` callback the caller supplies.

## Source

- `crates/cw-parse/src/jsbuild.rs` — definition of `JsRepo`

## How it works

`JsRepo::read` loops over the file paths and picks files by name. A `package.json` becomes a [[JsPackage]], and its `workspaces` globs are noted (an array, or an object with `packages`). A `pnpm-workspace.yaml` adds globs through `parse_pnpm_workspace`. A `tsconfig.json` is read with `read_tsconfig`. A `jsconfig.json` is used only where its folder has no tsconfig. Then it notes each `yarn.lock` (Berry or not, by its `__metadata:` header) and each `.yarnrc.yml` folder, and calls `find_members`.

`find_members` tests each package against each workspace root with `glob_matches`. Globs run in order. A `!` glob removes a package that an earlier glob added. The workspace root's own package is not a member, and a package that one workspace already took is not taken again. It also builds a table from member name to member, so a name is found without a scan of all members.

`manager_of` picks the manager in this order. First the `packageManager` field of the nearest `package.json` that has one. Then the nearest lock file above. Then a `pnpm-workspace.yaml`. Then npm. The install folder is the lock file's folder, else the workspace root, else the package.

`resolve_member` looks up the whole specifier in that table, then cuts it back at each `/` until a member name matches. The longest name wins, and the rest of the specifier is the subpath.

`resolve_import` returns a file and an alias flag. It tries `paths` and `baseUrl` of the nearest config first, then `resolve_member` for a workspace package name. Relative specifiers return `(None, false)`.

## Items

Declared as `pub struct JsRepo`.

Members:

- `pub fn read(paths: &[String], read: &dyn Fn(&str) -> Option<String>) -> Self` — read the build files among `paths` through `read`.
- `pub fn package_at(&self, dir: &str) -> Option<&JsPackage>` — public method, returns `Option<&JsPackage>`; called by `JsRepo::manager_of`.
- `pub fn has_workspaces(&self) -> bool` — public method, returns `bool`.
- `pub fn members(&self) -> Vec<(&JsPackage, &str)>` — the packages that a workspace lists, with the root folder of the workspace that lists each. A package of the workspace root itself is not among them.
- `fn find_members(&mut self)` — private method; called by `JsRepo::read`.
- `fn member_at(&self, dir: &str) -> Option<(&JsPackage, String)>` — the workspace member in `dir`, with the root of its workspace.
- `pub fn manager_of(&self, dir: &str) -> PmInfo` — the package manager of the package in `dir`: what the nearest `package.json` that says so names in `packageManager`, else the lock file nearest above, else a workspace file, else npm.
- `pub fn config_for(&self, file: &str) -> Option<&TsConfig>` — the config that applies to a file: the nearest one up the tree.
- `pub fn resolve_member(&self, files: &HashSet<&str>, spec: &str) -> Option<String>` — the file a workspace package's name or subpath names.
- `resolve_import` — the repository file an import of `spec` in `from` names, and whether the specifier is an alias of the repository whether or not a file was found. The order: `paths`, `baseUrl`, a workspace package by name.

## Depends on

- [[Jsbuild Module]] — uses `PmInfo`, `TsConfig`, `ancestors`, `glob_matches`
- [[JsPackage]] — uses `JsPackage`, `entry_specs`, `subpath_specs`
- [[Manager Detect Module]] — uses `LOCK_FILES`, `parse_package_manager`
- [[Manager]] — uses `Manager`

## Used by

- [[Jsbuild Module]] — from `a_package_that_two_workspaces_list_belongs_to_the_first`, `a_specifier_names_the_longest_member_and_the_later_of_two_with_one_name`, `a_workspace_lists_its_members_and_names_their_entries`, `the_nearest_config_applies_and_references_change_nothing`
- [[Scan Module]] — from `Scan`, `parse_other`, `read`
- [[Discover Module]] — from `Ctx`, `add_group`, `new`
- [[Testmap Module]] — from `Env`, `gather`
- [[Js Module]] — from `command`, `package_runner`
- [[cw-wiki]] — from `js_deps`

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

The tests in `crates/cw-parse/src/jsbuild/tests.rs` build a `JsRepo` from a list of paths and file texts, with no disk, and check what it answers:

- Config choice: the nearest `tsconfig.json` applies to a file, a root config covers files outside a sub-package, and `references` change nothing.
- Workspaces: members come from `workspaces` as an array or as an object, from `pnpm-workspace.yaml` in block and flow form, with `!` exclusions. The workspace root's own package is not a member. A package that two workspaces list belongs to the first, also with hundreds of packages.
- Names: `resolve_member` finds the source file behind `exports`, a subpath and `main`, gives `None` for an excluded or unknown name, takes the longest member name, takes the later of two members with one name, and ignores empty names.
- Package manager: the `packageManager` field wins, then the lock file, then npm. The tests cover pnpm, classic Yarn, Yarn Berry (with its install command) and Bun, and a field in a root reaches every folder below it.
- Lock files: the pinned version is read from npm, pnpm, Yarn and Bun locks. A lock format or version the reader does not know claims no version.

The `cw-wiki` tests (health, pipeline, test map and test files) scan JavaScript and TypeScript workspaces and check the written notes: dependency versions with the locked version, install and run commands, and which tests cover which files. The explanation tests only run a scan and check nothing about build files.

Left unprotected: `resolve_import` as a whole has no test that I found, in this crate or in `cw-wiki`, so the order of `paths`, `baseUrl` and a workspace name is checked only through pieces. A Berry decision from `.yarnrc.yml` is not pinned. A `jsconfig.json` beside a tsconfig is left to the scan tests.

## Gotchas

- A `packageManager` field wins over a lock file of another manager. A lock file of that manager is then looked for.
- `bun.lockb` is binary. It names bun but counts as no lock file, so the install command has no frozen flag.
- A yarn lock counts as Berry from a `packageManager` major of 2 or more, else from `.yarnrc.yml` or the lock header.
- The alias flag can be true with no file found. It means the import is the repository's own, not an outside package.
- A package with no `name` can never be resolved by name. Of two members with the same name, the later one answers.
- A package listed by two workspaces belongs to the one that is read first (the shorter root path sorts first).

## See also

- [[_index]]
- [[Jsbuild Module]]
