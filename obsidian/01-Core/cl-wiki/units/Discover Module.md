---
tags: [core, cl-wiki, module]
---

# Discover Module

> Finding the units of a repository, one step after another.

## What it does

A repository is split into units: a crate, a Python project, a Go module, a JavaScript package, a C# project, a CMake target. Each unit gets its own notes. This module finds those units for every language except Rust's own Cargo packages, which the scanner reads itself. It groups the scanned files, attaches build files, names each unit, finds its entry points and lock file, and records which unit each file belongs to.

## Source

- `crates/cl-wiki/src/units/discover.rs` — module `cl_wiki::units::discover`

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

- [[cl-wiki]] — from `link_units`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/opening.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`
- and 4 more

```sh
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The tests inline in `crates/cl-wiki/src/units/tests.rs` run `discover` on small repositories in a temporary folder. They hold that each C# project, Go module, Gradle module and CMake target is a unit with its build files, lock file, entry points and dependencies. Files without a build file are grouped by namespace or folder. A header sits with its source, and a vendored tree gets no unit.

The pipeline tests run discovery through full syncs. A React project resolves its `tsconfig` aliases and is named by its `package.json`, a pnpm workspace has a unit for each package, a Python source layout without init files is one unit, test files are not counted as modules, and notes follow their unit when its name or module path changes. The moved-note tests check that a renamed package or program takes its notes along, and that CMake targets sharing one manifest are not taken for a rename. A retire test checks that a repository without code gets a home note that names no crates and no packages.

The briefing and explanation tests only build small fixtures on top of discovery and assert nothing about units.

Unprotected: I found no case where `unique_name` has to add a family suffix or a number because two units share a name.

## Gotchas

- A group that holds only configuration files and test suites makes no unit. A C# test project is still a project, and a C group of tests only lists its files as test code.
- The key of the repository's own unit is `root-` plus the family suffix, so it survives a rename of the checkout folder.
- A Go module's `go.sum` is its lock file, kept apart from the files a note describes, as the C# lock file is.
- Build files are read as text, never executed.
- A lone `main` in Java, C#, Go or C counts as the unit's declared entry; a lone Python script does not.
- A Kotlin module takes the nearest Gradle version catalog in place of a lock file; a module of Java alone has none.

## See also

- [[_index]]
- [[cl-wiki]]
