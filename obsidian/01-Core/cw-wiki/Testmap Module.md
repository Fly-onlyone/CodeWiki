---
tags: [core, cw-wiki, module]
---

# Testmap Module

> Test map: which tests exist, what they exercise, and which to run after a change.

## What it does

Answers three questions about tests, in seven languages: Rust, C#, Go, Java and Kotlin, C and C++, Python, TypeScript and JavaScript. Which tests exist, which source files do they reach, and which files has no test reached? After these files change, which tests should I run, and with which command? And for a set of files, such as the files of one wiki note, which separate test files are nearest? It works without coverage data. A test reaches a file when it can get there through the file dependency graph. That means can reach, not does execute.

## Source

- `crates/cw-wiki/src/testmap.rs` — module `cw_wiki::testmap`

## How it works

Reachability is the same for every language. Two things differ, and a `TestLanguage` entry holds both: what a test is, and the command that runs it. The static `LANGUAGES` list holds one entry per language.

`gather` reads the facts of a repository (from the index, or from a scan through `test_map_of`) and builds an `Env` of project facts. For each file of a known language, the entry says whether it is test code and which tests it holds. Files kept apart from the code are integration tests; other files with tests are unit tests, and `credits_of` credits a Rust unit-test file beside its module to that module. The entry then derives a command. `gather` also adds what the import graph lacks: a C header and its source merge, and `go_package_groups` builds a `Groups` relation, since Go test files build with every file of their folder without importing it.

`map_of` numbers the files in path order and runs `TestReach`, a breadth-first search that finds every test file that depends on a source file, with its step count. A group's tests are reached in one step. One step is direct and listed in full. Farther files are indirect: `indirect` names the first 8 (`MAX_LISTED`) and `indirect_total` counts all. A file with functions and no tests reaching it is `untested`.

`TestMap::nearest` merges the nearest lists of a set of files. `impacted_tests` sorts the changed paths and hands them to `reached_by`. That function walks from each changed file with `distances`, which expands groups too, and adds the unit-test files kept apart that are credited to the file, at distance 0. It keeps each test file with its smallest distance and the changed files that reach it, and lists changed source files no test reaches. `impacted_tests` sorts nearest first and folds files into commands.

## Items

- [[TestKind]] — where a test is written.
- `pub struct TestCase` — one test: its name and the line it starts on.
- `pub struct TestFile` — A file that contains tests.
- `pub struct FileTests` — how one source file is tested.
- `pub struct TestMap` — the tests of a repository and how they reach its source files.
- `fn language_of(language: Language) -> Option<&'static dyn TestLanguage>` — private function, returns `Option<&'static dyn TestLanguage>`; called by `gather`.
- `fn parent_dir(path: &str) -> &str` — private function, returns `&str`; called by `JsTests::command`, `JvmTests::gradle`, `JvmTests::maven`, `JvmTests::module`.
- `fn join_path(dir: &str, name: &str) -> String` — private function, returns `String`; called by `JvmTests::gradle`, `JvmTests::is_gradle`, `JvmTests::maven`, `JvmTests::module` and 2 more.
- `fn gather(root: &Path, repo: &RepoView) -> Facts` — private function, returns `Facts`; called by `impacted_tests`, `map_of`.
- `distances` — Breadth-first distances from `start` along `next` and `groups`, `start` itself at 0.
- `pub fn test_map(root: &Path, index: &Index) -> Result<TestMap>` — tests per file and the files nothing tests.
- `pub fn test_map_of(root: &Path, facts: &RepoFacts) -> TestMap` — `test_map` from the facts of a scan, for a caller that has no index: the same map for the same repository.
- `fn map_of(root: &Path, repo: &RepoView) -> TestMap` — private function, returns `TestMap`; called by `test_map`, `test_map_of`.
- `pub const NEAR_HOPS: u32` — steps over the file dependency graph a test file may be from the code and still be one of its nearest tests.
- `pub struct NearTests` — the tests nearest to a set of source files, such as the files of one note. Two cases have no test file to list: `reached` false is code no test reaches at all; `reached` true with `hops` `None` is code that tests reach, its own or ones farther than `NEAR_HOPS` steps, with no test file that near.
- `pub struct ImpactedTestFile` — A test file worth running after a change.
- `fn commands_of(files: &[ImpactedTestFile]) -> Vec<String>` — the distinct commands that run every one of `files`, each language's folded as it folds them, in the order of `files` within a language.
- `pub struct Impact` — the tests that a set of changed files impacts.
- `pub fn impacted_tests(root: &Path, index: &Index, changed: &[String]) -> Result<Impact>` — tests to run when `changed` files change: tests in the changed files, and tests in every file that depends on them, however many hops away.
- `reached_by` — the test files (`is_test`) that `changed` files reach, each with the fewest hops from any of them and the changed files that reach it in their order, and the changed source files that no test file reaches.

And 16 more items.

Submodules: [[C Module (testmap)]], [[Csharp Module (testmap)]], [[Go Module (testmap)]], [[Js Module]], [[Jvm Module]], [[Python Module (testmap)]].

## Depends on

- [[Index]] — uses `Index`, `crates`, `edges`, `files`
- [[Rustscan Module]] — uses `build_script`, `is_test_path`, `is_unit_test_file`, `unit_test_parent`
- [[Language]] — uses `Language`, `from_path`, `is_c_family`
- [[Model Module]] — uses `Edge`, `FileRecord`
- [[Workspace Module]] — uses `module_path`, `owning_crate`
- [[Go Module (testmap)]] — uses `GoTests`, `go_package_groups`
- [[Detect Module]] — uses `is_test_file`, `references_a_test_framework`
- [[JsRepo]] — uses `JsRepo`, `read`

## Used by

- [[cw-wiki]] — from `a_file_many_tests_reach_through_a_barrel_names_eight_and_counts_all`, `a_python_project_without_pytest_runs_unittest_by_module_name`, `a_test_file_carries_no_suite_note_in_its_json`, `impact_of`
- [[Suites Module]] — from `Group`, `direct_units`, `file`, `map`
- [[JvmTests]] — from `JvmTests`, `classes`, `command`, `commands`
- [[Js Module]] — from `JsTests`, `command`, `commands`, `find_tests`
- [[Csharp Module (testmap)]] — from `CSharpTests`, `command`, `commands`, `is_test_file`
- [[Go Module (testmap)]] — from `GoTests`, `command`, `commands`, `go_package_groups`
- [[CTests]] — from `CTests`, `command`, `commands`, `is_test_file`
- [[PythonTests]] — from `PythonTests`, `command`, `commands`, `is_test_file`

## Tested by

8 tests inline in `crates/cw-wiki/src/testmap.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --lib testmap::tests::
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The tests in `crates/cw-wiki/tests/testmap.rs` and its language files build a small fixture repository for each language and hold the promises the wiki and the impact tool rely on:

- Each test file is found with its tests, its kind and the right command to run it, in Rust, C#, Go, the JVM languages, C++, Python and JavaScript, including the package managers' own commands.
- Source files are mapped to the tests that reach them directly or through other files, and a file no test reaches is listed as untested.
- In Go, every non-test file of a package reaches the test files of its folder directly, an external `_test` package included, while a package that imports it is one step farther.
- The tests a change can break are listed nearest first, with commands folded per language.
- Unit tests kept in a file beside their module are credited to that module and run with it.
- The map built from a scan equals the map built from the index, and a test file carries no suite note in its JSON.
- The nearest test files are the fewest steps away; at most eight are named and the rest are counted, also behind a barrel file. This guards the memory of the map.

The unit tests in `crates/cw-wiki/src/testmap/tests.rs` pin the Rust command for each kind of file, the breadth-first helpers, and that equal lists are stored once. They also compare with the old ways: Go package groups reach what the old package edges reached, and the unit-test files kept apart match a pass over all test files.

Left unprotected: only the languages and layouts the fixtures use. Memory use and run time are not measured. A test the parser cannot see, or one started by a script, is invisible to every test here.

## Gotchas

- A test file that itself changed is at distance 0.
- Paths with backslashes are normalised to slashes.
- `indirect` holds at most 8 paths. Use `indirect_total` for the real count.
- Go package groups are not edges and are not in the index. Only the map and `impacted_tests` know them, so a query on the edges alone will not show that a Go file reaches its package's tests.
- Rust: only files directly in a `tests/` folder get an integration command. Helper modules deeper in it get an empty command.
- Go, Java and Kotlin, and C and C++ fold the names of several tests into one filter. Past 8 names the run is the whole package, module or executable.
- C#: `--filter` is added only for VSTest projects. A project on Microsoft.Testing.Platform runs whole.
- Go benchmarks go to `-bench`. A file of benchmarks alone runs with `-run '^$'`, so it runs no test.
- A file with only declarations and re-exports is never called untested, because it has no functions.
- A test file that cannot be read from disk is skipped without an error.
- The nearest-test data holds numbers that point into `test_files` and is not saved in JSON. A map read back from JSON lists no nearest test files.
- The map does not know suites. [[Suites Module]] groups the integration test files into notes from this map, and `name_notes` fills each file's `note` afterwards, so a map straight from `test_map` has no suite note for any file.

## See also

- [[_index]]
- [[cw-wiki]]
