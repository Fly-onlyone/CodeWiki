---
tags: [core, cw-wiki, module]
---

# Discover Module

> Finding the units of a repository, one step after another.

## What it does

A repository is split into units: a crate, a Python project, a Go module, a JavaScript package, a C# project, a CMake target. Each unit gets its own notes. This module finds those units for every language except Rust's own Cargo packages, which the scanner reads itself. It groups the scanned files, attaches build files, names each unit, finds its entry points and lock file, and records which unit each file belongs to.

## Source

- `crates/cw-wiki/src/units/discover.rs` — module `cw_wiki::units::discover`

## How it works

`discover` builds a `Ctx`, a set of lookup tables over the scan: the modules each file defines, C# projects by folder, Go module folders, CMake targets, Python import roots and JavaScript build facts. They are read from files, never run.

Then the steps run in order. `add_crates` adds Cargo units. `group_files` puts each source file of the other languages into a `Group` by `group_key`: the nearest package, project or module, or the repository's own unit when none applies. Vendored files get no unit. `add_group` turns a group into a unit, unless it holds only configuration or test suites; a C# test project is still a project. `part_of` works out the shape (modules, folder, shared prefix), `manifest_paths` finds the build files, `own_name` names the unit, and `unique_name` adds the family suffix and a number if the name is taken. `lock_of` finds the lock file (the Gradle version catalog stands in for Kotlin). `entries_of` finds where code starts running. `register_files` records the owner unit of each file and which are test code. The dependency step lives in [[Deps Module]].

## Items

- `const CSHARP_SHARED: [&str; 2]` — files a C# project shares with its neighbours: package versions, and properties every project below the folder takes.
- `const CSHARP_LOCK: &str` — the lock file a C# project writes beside itself.
- `const GO_LOCK: &str` — the sums of a Go module's dependencies, kept apart from the files a note describes as the lock file of a C# project is.
- `const GRADLE_CATALOG: &str` — where Gradle's default version catalog stands, below the folder that holds `settings.gradle(.kts)`.
- `struct Group<'a>` — files of one unit that is still being put together.
- `struct Ctx<'a>` — the lookup tables every step reads.
- `struct Build` — what the steps that make units from groups build up.
- `struct Part<'g, 'a>` — A group on its way to becoming a unit.
- `discover` — find the units of a repository. `repo_name` names a unit that is the repository itself; `read` returns the text of a repo-relative file.
- `fn unique_name(base: String, used: &HashSet<String>, family: Family) -> String` — `base`, or `base` with the family's suffix and a number when a unit of that name exists already.

And 2 more private items with no comment.

Submodules: [[Deps Module]].

## Depends on

- [[Units Module]] — uses `Entry`, `Family`, `Manifest`, `ancestors`
- [[Detect Module]] — uses `is_c_entry`, `is_csharp_entry`, `is_csharp_test_attribute`, `is_go_entry`
- [[PythonRoots]] — uses `PythonRoots`, `in_package`, `project_of`, `read`
- [[Language]] — uses `Language`, `from_path`, `is_c_family`
- [[JsRepo]] — uses `JsRepo`, `manager_of`, `read`
- [[Gomod Module]] — uses `parse_go_mod`, `parse_go_work`
- [[Jsbuild Module]] — uses `PmInfo`, `resolve_js_entry`
- [[Package Json Module]] — uses `PackageJson`, `parse_package_json`

## Used by

- [[cw-wiki]] — from `link_units`

## Tested by

- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p codelore --test hook
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The pipeline tests in `crates/cw-wiki/tests/pipeline/js_python_units.rs` run discovery through full syncs. They check that a React project resolves its imports through `tsconfig` aliases and becomes one unit named by its `package.json`, that a pnpm workspace gets a unit per package, that a Python source layout without init files is one unit named by its build file, that an explained Python module survives a change of its module path, and that notes follow their unit when its folder changes. The explained-note tests in `crates/cw-wiki/tests/pipeline/explained.rs` build on the units this module finds, in a Rust fixture where units come from the scanner's crates.

The hook and plugin tests of `codelore` only reach it by running the real program on small demo repositories (the hook tests) or by reading plugin files (the plugin tests), and they check nothing about units. The briefing tests and the explanation tests use small fixtures in the same way.

The tests inline in the units module cover the other languages, and the test map tests also depend on discovery, but they are not listed as tests of this module.

Not pinned down by the files above: Go workspaces, C targets and the naming collision step `unique_name` have no case in them.

## Gotchas

- A group that holds only configuration files and test suites makes no unit. A C# test project is still a project, and a C group of tests only lists its files as test code.
- The key of the repository's own unit is `root-` plus the family suffix, so it survives a rename of the checkout folder.
- Go sums are kept apart from the C# lock file handling.
- Build files are read as text, never executed.
- A lone `main` in Java, C#, Go or C counts as the unit's declared entry; a lone Python script does not.
- A Kotlin module takes the nearest Gradle version catalog in place of a lock file; a module of Java alone has none.

## See also

- [[_index]]
- [[cw-wiki]]
