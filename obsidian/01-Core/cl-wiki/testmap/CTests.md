---
tags: [core, cl-wiki]
---

# CTests

> `CTests` struct defined in `cl_wiki::testmap::c` with 11 methods.

## What it does

`CTests` is the C and C++ entry in the list of test languages. It decides which files are test files, which tests a file holds, and which command runs them. It stands for the whole C family: `covers` is true for C as well as C++.

## Source

- `crates/cl-wiki/src/testmap/c.rs` — definition of `CTests`

## How it works

`is_test_file` accepts a file by name or folder, or a source of a CMake target that CTest discovers or that links a test framework. `tests` returns the macro tests the parser recorded, named as the framework names them (`Suite.Name`). If a file has none but belongs to a target CTest registers as a plain executable, its `main` stands for the whole program, named after the CTest test.

`command` picks the narrowest run it can. With discovered tests: `ctest -R` over a regex per test. A parameterized or typed GoogleTest uses a pattern that matches `Prefix/Suite.Name/N`. With a plain registration: `ctest -R` of the registered names. Otherwise the executable with its framework filter (`--gtest_filter`, `--run_test`, `--test-case`, or quoted Catch names). If nothing fits, every CTest test runs. Without CMake there is no target and the command is empty. `commands` merges the per-file commands; see [[C Module (testmap)]].

## Items

Declared as `pub(super) struct CTests`.

Members:

- `fn target<'e>(env: &'e Env, path: &str) -> Option<&'e Target>` — the CMake target that lists `path`.
- `fn registration(env: &Env, target: &Target) -> Registration` — private method, returns `Registration`; called by `CTests::command`, `CTests::is_test_file`.
- `fn name_of(symbol: &Symbol) -> Option<&str>` — the test frameworks' own names for a test: `Suite.Name` for GoogleTest.
- `fn framework(symbol: &Symbol) -> Option<&str>` — private method, returns `Option<&str>`; called by `CTests::command`.
- `fn ctest_alternative(symbol: &Symbol, name: &str) -> String` — A CTest regex for one test.
- `fn language(&self) -> Language` — C++ stands for the whole C family; see `covers`.
- `fn covers(&self, language: Language) -> bool` — true for every language of the C family.
- `fn is_test_file(&self, env: &Env, path: &str) -> bool` — A file in a test folder or named like a test, and the sources of a CMake target that CTest runs or that links a test framework.
- `fn command(&self, env: &Env, path: &str, _: TestKind, tests: &[TestCase]) -> String` — with CMake: `ctest --test-dir build -R '<tests>'` for what CTest knows by name, else the test executable with its framework's filter (`./build/<folder>/<target> --gtest_filter=A.B`), else every test: `ctest --test-dir build`. The folder `build` is a guess: it is where `cmake -S . -B build` puts a build. Without CMake there is no executable to name, and no command.
- `fn commands(&self, files: &[&ImpactedTestFile]) -> Vec<String>` — one command for each test executable, over the tests of every impacted file of it; every CTest regex folds into one `ctest` run. Past `MAX_C_TESTS` names the executable or CTest runs whole.

## Depends on

- [[Testmap Module]] — uses `Env`, `ImpactedTestFile`, `TestCase`, `TestLanguage`
- [[C Module (testmap)]] — uses `CFilter`, `MAX_C_TESTS`, `Registration`, `regex_escape`
- [[C Module]] — uses `TEST_ATTR`, `TEST_FRAMEWORK_ATTR`, `TEST_NAME_ATTR`
- [[Detect Module]] — uses `is_test_file`, `links_a_test_framework`
- [[Language]] — uses `Language`, `is_c_family`
- [[Cmake Module]] — uses `Target`
- [[Symbol]] — uses `Symbol`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Testmap Module]] — from `LANGUAGES`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The C and C++ tests of the map run `CTests` against CMake fixtures. They hold that tests are named as each framework names them (`Circle.Area` for GoogleTest, the title for Catch2, the case name for Boost.Test). Tests CTest discovers get an anchored `ctest -R` regex, and a parameterized test gets an unanchored one. A plain `add_test` program is named by its registration, and Catch2 and Boost.Test executables get their own filters. A folder with no build file has no command. Many tests in one run fall back to the whole `ctest` or the whole executable. A header nothing includes is untested. A shared test checks that the map from a scan equals the map from the index, on the C++ fixture too.

The tests of unit tests in their own files and of build scripts use Rust fixtures only, so they do not run this code path for C.

Unprotected: the doctest filter, and the whole-`ctest` fallback for a Catch title with a quote or bracket. A title with a comma is checked only as a name, not as a command.

## Gotchas

- A program CTest runs as a smoke test is not a test file unless it links a test framework.
- The `build` folder name is a guess.
- A Catch test name with a comma, quote or bracket cannot be written in the filter, so the run becomes the whole `ctest`.

## See also

- [[_index]]
- [[C Module (testmap)]]
