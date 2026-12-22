---
tags: [core, cl-wiki]
---

# Machine

> Reads the files a build on this machine left behind: the sources cargo unpacked into its registry cache, and `node_modules`.

## What it does

A note about an outside package, such as a crate, an npm package or a NuGet package, should say what the package is. That text is in no file of the repository. `Machine` is the `PackageInfo` that finds it in files a build left on this computer. It makes no network call. On a machine that has never built the repository it finds nothing.

## Source

- `crates/cl-wiki/src/manifests.rs` — definition of `Machine`

## How it works

`Machine::new` takes the cargo home from `CARGO_HOME`, or from a `.cargo` folder in the user's home folder (`USERPROFILE`, else `HOME`). It takes the NuGet folder from `NUGET_PACKAGES`, or `.nuget/packages` in the home folder. `with_cargo_home` lists the folders under `registry/src`, one per registry, in sorted order. `with_nuget` keeps the NuGet folder only if it is a folder that exists.

The `describe` and `describe_in` methods depend on the language:

- Rust: it looks in each registry for a folder named after the package and its locked version, reads its `Cargo.toml` and takes the package description. Without a locked version it takes the newest copy whose folder name starts with the package name and a digit.
- TypeScript and JavaScript: it reads `package.json` under `node_modules/<package>`, with whitespace folded to single spaces. `describe_in` also looks in the `node_modules` of each workspace folder it is given first, then at the repository root, and for each of these also in pnpm's hoisted store (`node_modules/.pnpm/node_modules`). An empty description is skipped and the next place is tried.
- C#: it finds the NuGet folder named like the package, else the first that continues it, takes the locked version folder or the newest, and reads `description` from the `.nuspec`.

Other languages give nothing.

The free function `describe` in [[Manifests Module]] calls `describe_in` with the package's published name, its locked version and the folders of the JavaScript units. What `Machine` finds wins; what it does not find is taken from the `packages.json` an earlier run kept in the vault's manifest folder.

## Items

Declared as `pub struct Machine`.

Members:

- `pub fn new(root: &Path) -> Self` — for the repository at `root`, with the cargo home the environment names (`CARGO_HOME`, or `.cargo` in the user's home folder).
- `pub fn with_nuget(mut self, folder: Option<PathBuf>) -> Self` — the same machine with NuGet's package folder given.
- `pub fn with_cargo_home(root: &Path, cargo_home: Option<&Path>) -> Self` — as `Machine::new`, with the cargo home given.
- `fn nuget_description(&self, package: &str, version: Option<&str>) -> Option<String>` — the `description` of the NuGet package a namespace root names, from the `.nuspec` NuGet unpacked next to the package. NuGet names its folders by the lowercase id, so the package is the folder named like `package`, else the first one that continues it.
- `fn node_description(&self, package: &str, dirs: &[&str]) -> Option<String>` — the `description` of the `package.json` that `node_modules` holds for `package`: in the folders `dirs` (each package of a workspace has its own), then at the repository root, then in pnpm's hoisted store. A pnpm `node_modules/<name>` is a link into `.pnpm`, and reading through it needs nothing more than reading a folder.
- `describe_in` — public method, returns `Option<String>`.
- `fn describe(&self, language: Language, package: &str, version: Option<&str>) -> Option<String>` — public method, returns `Option<String>`; called by `Machine::describe_in`.

And 1 more private item with no comment.

## Depends on

- [[Manifests Module]] — uses `PackageInfo`, `nuget`
- [[Workspace Module]] — uses `package_description`
- [[Xml Module]] — uses `xml_element`
- [[Workflows Module]] — uses `file_name`
- [[Language]] — uses `Language`
- [[Key]] — uses `path`

## Used by

- [[Manifests Module]] — from `a_nuget_description_comes_from_the_unpacked_package`, `reads_a_description_from_the_cargo_cache_and_node_modules`, `reads_go_requirements_from_the_go_mod_and_the_go_sum`, `reads_node_modules_of_a_workspace_package_and_of_pnpms_store`
- [[cl-wiki]] — from `the_installed_description_of_a_package_reads_through_node_modules`
- [[Service Module]] — from `run_update`

## Tested by

10 tests inline in `crates/cl-wiki/src/manifests.rs`.

- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cl-wiki --lib manifests::tests::
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

Inline tests in `crates/cl-wiki/src/manifests.rs` build fake cargo caches, `node_modules` folders and NuGet folders in temporary folders, so they never read the real machine. They pin that:

- a description is read from the cargo registry cache and from `node_modules`;
- the `node_modules` of a workspace package and pnpm's hoisted store are read;
- a NuGet description comes from the `.nuspec` of the unpacked package;
- a description found once is kept in the vault and used when the machine no longer has it (the fall-back that [[Manifests Module]] gives).

The pipeline tests build a `Machine` in one case only: the installed description of a package that reads through `node_modules`, with the cargo home left out so the test does not read the real one. The JavaScript and Python unit tests run generation without package info.

Unprotected: the choice of the newest copy when no version is locked, the lower-casing of NuGet folder names, the environment lookup for `CARGO_HOME`, `NUGET_PACKAGES`, `USERPROFILE` and `HOME`, more than one registry folder, and an unreadable file are not covered by a case you can name. Languages other than Rust, TypeScript, JavaScript and C# giving nothing is not asserted either.

## Gotchas

- Results differ between machines. That is why [[Manifests Module]] saves what was found in `packages.json` and falls back to it.
- Without a lock file the newest cached copy may not be the version the repository uses.
- A missing registry folder or an unreadable file gives no description, with no error.
- NuGet names its folders in lowercase, so the lookup lowercases the package name.
- Besides the repository root, `node_modules` is read only from the workspace folders it is given, not from parent folders.

## See also

- [[_index]]
- [[Manifests Module]]
