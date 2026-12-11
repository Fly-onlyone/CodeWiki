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

`gather` reads the facts of a repository (from the index, or straight from a scan through `test_map_of`) and builds an `Env`: crates, symbols by file, C# projects, Go modules, CMake targets, JavaScript and Python project facts. For each file whose language is known, the entry says whether it is test code and which tests it holds. Files kept apart from the code (a `tests` folder, a test project, `_test.go`) are integration tests; other files with tests are unit tests. The entry then derives a command. Rust scans the text lexically; the other languages read the symbols and attributes the parser recorded, and JavaScript reads the titled calls of `test`, `it` and `describe`.

`gather` also adds edges the import graph lacks: every non-test file of a Go folder is a dependency of that folder's tests, and a C header and its source merge into one module.

`map_of` numbers the files in path order and runs `TestReach`, a breadth-first search over the numbered graph that finds, for each source file, every test file that depends on it with its step count. One step is direct, more is indirect. The search also keeps the nearest `Integration` test files. A file with functions, no unit tests and no test reaching it goes into `untested`. `TestMap::nearest` answers for a set of files, up to `NEAR_HOPS` steps, listing at most eight files.

`impacted_tests` walks from each changed file, keeps each test file with its smallest distance, sorts nearest first, and asks each language to fold its files into distinct commands.

## Items

- [[TestKind]] — where a test is written.
- `pub struct TestCase` — one test: its name and the line it starts on.
- `pub struct TestFile` — A file that contains tests.
- `pub struct FileTests` — how one source file is tested.
- `pub struct TestMap` — the tests of a repository and how they reach its source files.
- `trait TestLanguage: Sync` — the two things that differ between languages: what a test is, and the command that runs one. Everything else about the map is reachability over the dependency graph.
- `fn language_of(language: Language) -> Option<&'static dyn TestLanguage>` — private function, returns `Option<&'static dyn TestLanguage>`; called by `gather`.
- `fn parent_dir(path: &str) -> &str` — private function, returns `&str`; called by `JsTests::command`, `JvmTests::gradle`, `JvmTests::maven`, `JvmTests::module`.
- `fn join_path(dir: &str, name: &str) -> String` — private function, returns `String`; called by `JvmTests::gradle`, `JvmTests::is_gradle`, `JvmTests::maven`, `JvmTests::module` and 2 more.
- `fn gather(root: &Path, repo: &RepoView) -> Facts` — private function, returns `Facts`; called by `impacted_tests`, `map_of`.
- `distances` — Breadth-first distances from `start` along `next`, `start` itself at 0.
- `pub fn test_map(root: &Path, index: &Index) -> Result<TestMap>` — tests per file and the files nothing tests.
- `pub fn test_map_of(root: &Path, facts: &RepoFacts) -> TestMap` — `test_map` from the facts of a scan, for a caller that has no index: the same map for the same repository.
- `fn map_of(root: &Path, repo: &RepoView) -> TestMap` — private function, returns `TestMap`; called by `test_map`, `test_map_of`.
- `pub const NEAR_HOPS: u32` — steps over the file dependency graph a test file may be from the code and still be one of its nearest tests.
- `pub struct NearTests` — the tests nearest to a set of source files, such as the files of one note. Two cases have no test file to list: `reached` false is code no test reaches at all; `reached` true with `hops` `None` is code that tests reach, its own or ones farther than `NEAR_HOPS` steps, with no test file that near.
- `pub struct ImpactedTestFile` — A test file worth running after a change.
- `fn commands_of(files: &[ImpactedTestFile]) -> Vec<String>` — the distinct commands that run every one of `files`, each language's folded as it folds them, in the order of `files` within a language.
- `pub struct Impact` — the tests that a set of changed files impacts.
- `pub fn impacted_tests(root: &Path, index: &Index, changed: &[String]) -> Result<Impact>` — tests to run when `changed` files change: tests in the changed files, and tests in every file that depends on them, however many hops away.

And 10 more items.

Submodules: [[C Module (testmap)]], [[Csharp Module (testmap)]], [[Go Module (testmap)]], [[Js Module]], [[Jvm Module]], [[Python Module (testmap)]].

## Depends on

- [[Index]] — uses `Index`, `crates`, `edges`, `files`
- [[Rustscan Module]] — uses `build_script`, `is_test_path`, `is_unit_test_file`, `unit_test_parent`
- [[Language]] — uses `Language`, `from_path`, `is_c_family`
- [[Model Module]] — uses `Edge`, `FileRecord`
- [[Workspace Module]] — uses `module_path`, `owning_crate`
- [[Go Module (testmap)]] — uses `GoTests`, `add_go_package_dependents`
- [[JsRepo]] — uses `JsRepo`, `read`
- [[PythonRoots]] — uses `PythonRoots`, `read`

## Used by

- [[cw-wiki]] — from `a_python_project_without_pytest_runs_unittest_by_module_name`, `a_test_file_carries_no_suite_note_in_its_json`, `impact_of`, `lists_the_cpp_tests_a_change_can_break`
- [[JvmTests]] — from `JvmTests`, `classes`, `command`, `commands`
- [[Js Module]] — from `JsTests`, `command`, `commands`, `find_tests`
- [[Csharp Module (testmap)]] — from `CSharpTests`, `command`, `commands`, `is_test_file`
- [[CTests]] — from `CTests`, `command`, `commands`, `is_test_file`
- [[PythonTests]] — from `PythonTests`, `command`, `commands`, `is_test_file`
- [[Go Module (testmap)]] — from `GoTests`, `command`, `commands`, `is_test_file`
- [[Suites Module]] — from `Group`, `name_notes`, `scripted_tests`, `suite`

## Tested by

3 tests inline in `crates/cw-wiki/src/testmap.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --lib testmap::
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

The tests in `crates/cw-wiki/tests/testmap.rs` build a small fixture repository for each language and hold the promises the wiki and the impact tool rely on:

- Each test file is found with its tests, its kind and the right command to run it, in Rust, C#, Go, the JVM languages, C++, Python and JavaScript, including the package managers' own commands.
- Source files are mapped to the tests that reach them directly or through other files, and a file no test reaches is listed as untested.
- The tests a change can break are listed nearest first, with commands folded per language, and many tests in one file or run fall back to running the whole file.
- The map built from a scan equals the map built from the index, and a test file carries no suite note in its JSON.
- The nearest test files are the ones fewest steps away.
- A check run notes each file no test reaches.

The inline tests pin the breadth-first helper and show that the numbered search finds exactly what it finds.

Left unprotected: only the languages and layouts the fixtures use are covered, and the cap of eight names per filter is tested only for a few languages. A test the parser cannot see, or one started by a script, is invisible to every test here.

## Gotchas

- A test file that itself changed is at distance 0.
- Paths with backslashes are normalised to slashes.
- Rust: only files directly in a `tests/` folder get an integration command. Helper modules deeper in it get an empty command.
- Go, Java and Kotlin, and C and C++ fold the names of several tests into one filter. Past 8 names the run is the whole package, module or executable, because a long list would not save time.
- C#: `--filter` is added only for VSTest projects. A project on Microsoft.Testing.Platform runs whole, since its filter syntax differs.
- Go benchmarks go to `-bench`. A file of benchmarks alone runs with `-run '^$'`, so it runs no test.
- A file with only declarations and re-exports is never called untested, because it has no functions.
- A test file that cannot be read from disk is skipped without an error.
- The nearest-test data is not saved in JSON. A map read back from JSON lists no nearest test files.

## See also

- [[_index]]
- [[cw-wiki]]
