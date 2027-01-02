---
tags: [core, cl-wiki, module]
---

# Units Module

> Units: the top-level parts of a repository, each with its own folder under `01-Core`.

## What it does

Finds the top-level parts of a repository, called units. Each unit gets its own folder under `01-Core` in the vault. A Cargo package is a unit. For Python, JavaScript and TypeScript, Java and Kotlin, C#, Go, and C and C++ the scanner has no manifest it understands, so this module derives units from the layout and the build files. Every unit has the same shape ([[Unit]]), so the planner and the renderer treat Rust and other languages alike. It also decides which non-Rust files are test code.

The file `units.rs` itself holds the shared types and helpers: `Manifest`, `Entry`, [[Unit]], [[Units]] with its lookups from a symbol or a file to its unit, the language families, and small path helpers such as `slug` and `resolve_relative`. The work is in four submodules: discovery, test file detection, the `package.json` reader and the XML reader.

## Source

- `crates/cl-wiki/src/units.rs` — module `cl_wiki::units`

## How it works

`discover` builds a [[Units]] value in three steps.

1. Each crate from the scan becomes a Rust unit. Its entry is `main` when the crate has a binary.
2. Every non-Rust source file is put into a group by language family. Python files group by top-level package, or by project (the folder of the nearest build file) when they sit outside a regular package. JavaScript and TypeScript files group by the nearest folder with a `package.json`. Java and Kotlin files group by the nearest `pom.xml` or Gradle file. C# files group by the nearest `.csproj` folder. Go files group by the nearest `go.mod`. C and C++ files group by CMake target, else by folder. A file with no match falls back to its top folder or its package name.
3. Each group becomes a unit if it holds at least one real symbol outside test files. A C# project of tests is the exception: it still becomes a unit, marked `tests`. The unit's root module is the common prefix of its module names. Manifests, lock file and package manager are found by family. A `package.json` supplies name, description, scripts and entries, and `resolve_js_entry` maps a built path such as `dist/x.js` back to a source file. Names and slugs are made unique, with a family suffix added on a clash.

Test code is found in two ways. `is_test_file` recognises it by folder names (`tests`, `__tests__`, `spec`, `e2e`, `testdata` for Go) and by file patterns such as `test_*.py`, `*.test.ts`, `*Test.java` and `*Spec.kt`. `discover` also marks files by what they hold: a C# test project, or a CMake target that CTest discovers or that links a test framework.

## Items

- `pub struct Manifest` — A build or dependency file that belongs to a unit.
- `pub struct Entry` — A symbol where execution starts.
- [[Unit]] — one top-level part of the repository.
- [[Units]] — every unit of a repository and the lookup from code to unit.
- `const WINDOW_TOOLKITS: [&str; 30]` — what a program with a window of its own, or a page in a browser, is built on, in the languages mapped here; `-` and `_` read the same.
- `pub(crate) fn main_program(units: &Units) -> Option<&Unit>` — the program a newcomer means by "the app": of those with a window, if there are any, the one built from the most parts of the repository. Tests, benchmarks and tools are never it. `None` when nothing here is a program.
- `enum Family` — language family: one unit never mixes two of these.
- `fn c_folder_unit(module: &str) -> String` — the folder unit a module belongs to when no CMake target says: the project folder under a container (`libs/net`), else its first name (`net` for `net::socket`), else the root.
- `pub(crate) fn resolve_relative(dir: &str, target: &str) -> Option<String>` — the repo-relative path that the relative `target` names from `dir`, with its `..` and `.` segments resolved and either slash accepted; `None` when it climbs out of the repository.
- `pub(crate) fn slug(name: &str) -> String` — lowercase name safe as a folder and as a tag.
- `fn go_module_name(path: &str) -> String` — what a Go module is called: the last element of its path, leaving out a major-version element (`github.com/acme/app/v2` is `app`).
- `fn parent_dir(path: &str) -> &str` — private function, returns `&str`; called by `Ctx::group_key`, `Ctx::new`, `Ctx::part_of`, `Ctx::python_manifest_paths` and 1 more.
- `fn join(dir: &str, file: &str) -> String` — private function, returns `String`; called by `Ctx::add_crates`, `Ctx::c_manifest_paths`, `Ctx::lock_of`, `Ctx::manifest_paths` and 3 more.
- `fn ancestors(dir: &str) -> Vec<&str>` — `dir` and each of its ancestors, nearest first, ending at the root (`""`).
- `fn nearest_with<'a>(files: &HashSet<&str>, dir: &'a str, names: &[&str]) -> Option<&'a str>` — nearest directory at or above `dir` that holds one of `names`.

Submodules: [[Detect Module]], [[Discover Module]], [[Package Json Module]], [[Xml Module]].

## Depends on

- [[Backstage Module]] — uses `is_backstage_path`
- [[Language]] — uses `Language`
- [[Unit]] — uses `Unit`
- [[Units]] — uses `Units`

## Used by

- [[Discover Module]] — from `Part`, `add_crates`, `add_group`, `c_manifest_paths`
- [[Manifests Module]] — from `asked_in`, `js_lock`, `js_locked`, `jvm_requirement`
- [[Filemap Module]] — from `key_of`, `make_folders`, `name_units`
- [[Deps Module]] — from `csharp_deps`, `go_deps`
- [[cl-wiki]] — from `starts_the_app`
- [[Unit]] — from `Unit`

## Tested by

21 tests in `crates/cl-wiki/src/units/tests.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/opening.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`
- and 4 more

```sh
cargo test -p cl-wiki --lib units::tests::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests of this module hold how units are found, language by language, on small hand-made repositories: a C# project, a Go module (with and without `go.mod` or a workspace file), a Gradle module of Java and Kotlin, and CMake targets are each one unit with the right name, root and manifests. Files without a build file are grouped by namespace, folder or top folder. A vendored tree gets no unit. A unit may hold both C and C++. The readers of `package.json` and project XML, the safe names and slugs, `resolve_js_entry`, and whole-word package matching are checked directly.

They also hold what counts as test code: the file patterns for Python, TypeScript, Java, Kotlin, C#, Go, C and C++, and the C# test attributes.

The pipeline suite in `crates/cl-wiki/tests/pipeline/js_python_units.rs` runs the whole generator and shows units through their notes. A React project is one unit named by its `package.json`, and its `@/` aliases link modules, never packages. A pnpm workspace gets one unit for each package, and `@acme/ui` is a unit, not an outside package. A Python src layout with no `__init__.py` is one unit whose imports resolve. A unit that gains a `name` moves its notes to a new folder, and what an agent wrote goes with them. A package counts and lists its modules without its test files. The move tests check that a renamed Rust package keeps its notes and their explanations.

The retire, explanation and briefing suites only generate a wiki on a small fixture, and check nothing about how units are found.

Left unprotected: the family suffix added on a name clash, the key `root-` plus a suffix for the repository itself, and `index_of_file` alone.

## Gotchas

- A unit never mixes language families. A repository with Python and TypeScript gets separate units. Java and Kotlin, and C and C++, count as one family each.
- Configuration files or test suites alone do not make a unit.
- Unit names and folder slugs are kept unique separately, because a unit's key may equal its folder name.
- The unit that is the repository itself is keyed `root-` plus the family suffix, so its key survives a rename of the checkout folder.
- Manifests are read through a callback. When it returns nothing (as with `Repo::new`), the unit is still found but its manifest text is empty.
- A C or C++ file that belongs to no module (vendored trees) gets no unit.
- A CMake target that CTest only runs as a smoke test is still a program. Only a discovery command such as `gtest_discover_tests` marks its tests as tests of other code.

## See also

- [[_index]]
- [[cl-wiki]]
