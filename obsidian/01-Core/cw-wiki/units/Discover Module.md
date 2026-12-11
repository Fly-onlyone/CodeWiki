---
tags: [core, cw-wiki, module]
---

# Discover Module

> Finding the units of a repository, one step after another.

## What it does

The steps share a `Ctx`, the lookup tables over the scanned facts.

## Source

- `crates/cw-wiki/src/units/discover.rs` — module `cw_wiki::units::discover`

## How it works

What the functions of this module call:

1. `discover` calls `Ctx::new`. `Ctx::new` calls `parent_dir` in [[Units Module]], then `read_cmake` in [[Cmake Module]], then `c_module_map` in [[Cfamily Module]], then `PythonRoots::read` in [[PythonRoots]], then `JsRepo::read` in [[JsRepo]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[Tests of codewiki (hook.rs)]] — `crates/codewiki/tests/hook.rs`
- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p codewiki --test hook
cargo test -p codewiki --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[cw-wiki]]
