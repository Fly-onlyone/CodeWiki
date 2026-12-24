---
tags: [core, cl-wiki]
---

# PythonTests

> `PythonTests` struct defined in `cl_wiki::testmap::python` with 8 methods.

## What it does

The Python entry in the test map's list of languages. It fills in the two things that differ between languages: what a test is, and the command that runs it. Details of the rules are in [[Python Module (testmap)]].

## Source

- `crates/cl-wiki/src/testmap/python.rs` — definition of `PythonTests`

## How it works

`is_test_file` calls `is_test_path`. `tests` asks the scanned symbols of the file for functions and methods that `name_of` accepts, such as `test_a` or `TestC::test_m`, and skips `conftest.py`. `command` finds the owning project with `project_dir` (through [[PythonRoots]]), reads its settings once with `project`, and writes either a pytest line or a unittest line. A project that names pytest gets `pytest`. One that does not, but has a test file unittest cannot run, gets `python -m pytest`. A project below the root gets `cd <folder> &&` in front.

`commands` merges the commands of all impacted files by their head, up to and including the runner. For pytest, a file named whole swallows the ids inside it, past 8 names it names files, and past 8 files it runs the whole project. For unittest, past 8 names it names modules and keeps them all.

## Items

Declared as `pub(super) struct PythonTests`.

Members:

- `fn project_dir<'e>(env: &'e Env, path: &str) -> &'e str` — the folder of the project that owns `path`; empty for the repository.
- `fn name_of(symbols: &[Symbol], symbol: &Symbol) -> Option<String>` — `Class::method` or `function`, the name of a test as pytest gives it.
- `fn language(&self) -> Language` — the language this entry follows.
- `fn is_test_file(&self, _: &Env, path: &str) -> bool` — any Python test file, `conftest.py` included.
- `fn command(&self, env: &Env, path: &str, _: TestKind, tests: &[TestCase]) -> String` — `pytest path/test_x.py::test_a path/test_x.py::TestC::test_m`, the same with `python -m pytest`, or `python -m unittest pkg.test_x.TestC.test_m`.
- `fn commands(&self, files: &[&ImpactedTestFile]) -> Vec<String>` — one run for each project and runner, over the tests of every impacted file in it: past `MAX_NAMES` names the files, past `MAX_FILES` files the whole project. unittest names its files however many they are: without arguments it looks only into packages, and finds nothing in a `tests` folder that is none.

And 1 more private item with no comment.

## Depends on

- [[Python Module (testmap)]] — uses `MAX_FILES`, `MAX_NAMES`, `PyProject`, `class_of`
- [[Testmap Module]] — uses `Env`, `ImpactedTestFile`, `TestCase`, `TestLanguage`
- [[Language]] — uses `Language`
- [[Symbol]] — uses `Symbol`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Python Module (testmap)]] — from `needs_pytest`, `read_project`
- [[Testmap Module]] — from `LANGUAGES`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

`PythonTests` is tested only through the Python cases of the test map. They show that tests are named as `test_place` and `TestOrders::test_add`, that `conftest.py` and a class that is no `Test*` class give no tests, and that the pytest command is exact, with the tool wrapper `uv.lock` names. A project of `TestCase` classes only runs `unittest` by module name, and one test function or plain `Test*` class turns it to `python -m pytest`. Many pytest tests run by file and then whole, and many unittest files are all named. A project below the root is entered first, and `poetry.lock` wraps the line. A wrong command would fail those exact-string checks.

The near-test and unit-test-file tests use other languages, so they add nothing here.

Left unprotected: a unittest file when the scan found no module symbol, which gives an empty command, and the caching of project settings by folder.

## Gotchas

- `command` gives an empty string for a unittest file when the scan found no module symbol.
- Project settings are cached by folder in `Env::py_projects`. A run of the map sees one answer for each folder.

## See also

- [[_index]]
- [[Python Module (testmap)]]
