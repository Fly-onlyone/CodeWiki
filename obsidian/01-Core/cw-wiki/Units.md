---
tags: [core, cw-wiki]
---

# Units

> Every unit of a repository and the lookup from code to unit.

## What it does

The list of all [[Unit]]s of a repository, plus lookup tables that map code to a unit. Given a symbol, the planner and the renderer use it to say which crate or package the symbol belongs to. It also remembers which non-Rust files are test code, and whether the repository has C or C++ tests.

## Source

- `crates/cw-wiki/src/units.rs` — definition of `Units`

## How it works

For a Rust symbol, `index_of` takes the first segment of its qualified name (the crate name) and looks it up with `rust_index`. For code in any other language it looks up the symbol's source file in a file map instead. `of_file` does the same lookup for a file and returns the unit itself, and `index_of_file` returns the unit's place in the list instead. The suite notes use it to find the unit of a test file. `by_name` finds a unit by its stable key. `is_test` says whether a file was found to be test code, and `c_tests` whether C or C++ tests exist. `all_rust` is true when every unit is Rust. The renderer uses that to choose the words crate or package.

## Items

Declared as `pub struct Units`.

Members:

- `pub fn c_tests(&self) -> bool` — true when the repository has tests written in C or C++.
- `pub fn index_of(&self, symbol: &Symbol) -> Option<usize>` — index of the unit that holds `symbol`.
- `pub fn rust_index(&self, qualified: &str) -> Option<usize>` — index of the crate a Rust path starts in.
- `pub fn is_test(&self, file: &str) -> bool` — true for a source file the units found to be test code: one that holds a test, or sits in a project of tests.
- `pub fn of_file(&self, file: &str) -> Option<&Unit>` — unit of a source file outside Rust.
- `pub fn index_of_file(&self, file: &str) -> Option<usize>` — index in `Units::list` of the unit of a source file outside Rust.
- `pub fn by_name(&self, name: &str) -> Option<&Unit>` — public method, returns `Option<&Unit>`.
- `pub fn all_rust(&self) -> bool` — public method, returns `bool`.

## Depends on

- [[Unit]] — uses `Unit`, `is_rust`
- [[Language]] — uses `from_path`
- [[Symbol]] — uses `Symbol`

## Used by

- [[cw-wiki]] — from `c_deps`, `import_deps`, `js_deps`, `link_units`
- [[Units Module]] — from `a_csharp_project_is_a_unit`, `a_gradle_module_of_java_and_kotlin_is_one_unit`, `a_project_that_names_no_reference_depends_on_what_it_imports`, `a_unit_may_hold_both_c_and_cpp`
- [[Suites Module]] — from `direct_units`, `engine`, `suites`, `unit_of_file`
- [[Workflows Module]] — from `job_facts`, `targets`, `unit_at_dir`, `unit_named`
- [[Repo]] — from `Repo`, `build`, `top_modules`, `unit_index`
- [[Stages Module]] — from `crate_flow_note`, `owners`, `type_notes`
- [[Discover Module]] — from `Build`, `add_crates`, `discover`
- [[Commands Module]] — from `c_commands`, `go_commands`

## Tested by

20 tests inline in `crates/cw-wiki/src/units.rs`.

- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-wiki --lib units::tests::
cargo test -p codelore --test hook
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

`Units` has no test of its own. It is filled by `discover`, and the inline tests of the units module check the result on small repositories: a C# project, a Go module, a Gradle module, CMake targets and files with no build file each land in the right unit, a vendored tree has none, and test files are told from code. Those checks use the lookups, so they hold the answers to "which unit holds this file" and "is this file a test".

The pipeline suite runs the whole generator and relies on the lookups to place symbols and test files, so a wrong unit would show as a wrong note, suite or command. It checks that a pnpm workspace gets one unit for each package, that a Python src layout is one unit, and that notes follow their unit when its folder changes. The pipeline files that build a Rust fixture (`pipeline.rs`, `explained.rs`) use the lookups only by placing symbols into crates; they assert on the notes that come out.

The briefing, explanation, plugin and hook suites do not test the lookups. The briefing and explanation suites generate a small wiki and check its text. The hook suite runs the `codelore` program against a demo project, and the plugin suite checks the plugin files in `plugins/`. They reach this code only because they build a wiki first.

Left unprotected: `rust_index` for a crate name that clashes, `by_name` for an unknown key, and `all_rust` for an empty repository are not tested directly. `index_of_file` is reached only through the suite notes.

## Gotchas

- A symbol in a file that belongs to no unit gives `None`.
- `all_rust` is false for an empty list: no unit at all is no Rust either.
- `is_test` covers only files outside Rust, found by `discover`. Rust test paths are judged elsewhere.
- The lookup maps are private and filled only by `discover`.

## See also

- [[_index]]
- [[Units Module]]
