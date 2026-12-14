---
tags: [core, cw-wiki]
---

# PythonTests

> `PythonTests` struct defined in `cw_wiki::testmap::python` with 8 methods.

## What it does

The Python entry in the test map's list of languages. It fills in the two things that differ between languages: what a test is, and the command that runs it. Details of the rules are in [[Python Module (testmap)]].

## Source

- `crates/cw-wiki/src/testmap/python.rs` — definition of `PythonTests`

## How it works

`is_test_file` calls `is_test_path`. `tests` asks the scanned symbols of the file for functions and methods that `name_of` accepts, such as `test_a` or `TestC::test_m`, and skips `conftest.py`. `command` finds the owning project with `project_dir` (through [[PythonRoots]]), reads its settings once with `project`, and writes either a pytest line or a unittest line. Pytest is used when the project names it or the test file imports `pytest`. A project below the root gets `cd <folder> &&` in front. `commands` merges the commands of all impacted files by their head, up to and including the runner. Past 8 names it names files. Past 8 files it runs the whole project. A file named whole swallows the ids inside it.

## Items

Declared as `pub(super) struct PythonTests`.

Members:

- `fn project_dir<'e>(env: &'e Env, path: &str) -> &'e str` — the folder of the project that owns `path`; empty for the repository.
- `fn project(env: &Env, dir: &str) -> PyProject` — private method, returns `PyProject`; called by `PythonTests::command`.
- `fn name_of(symbols: &[Symbol], symbol: &Symbol) -> Option<String>` — `Class::method` or `function`, the name of a test as pytest gives it.
- `fn language(&self) -> Language` — the language this entry follows.
- `fn is_test_file(&self, _: &Env, path: &str) -> bool` — any Python test file, `conftest.py` included.
- `fn command(&self, env: &Env, path: &str, _: TestKind, tests: &[TestCase]) -> String` — `pytest path/test_x.py::test_a path/test_x.py::TestC::test_m`, or `python -m unittest pkg.test_x.TestC.test_m`.
- `fn commands(&self, files: &[&ImpactedTestFile]) -> Vec<String>` — one run for each project and runner, over the tests of every impacted file in it: past `MAX_NAMES` names the files, past `MAX_FILES` files the whole project.

## Depends on

- [[Python Module (testmap)]] — uses `MAX_FILES`, `MAX_NAMES`, `PyProject`, `file_of`
- [[Testmap Module]] — uses `Env`, `ImpactedTestFile`, `TestCase`, `TestLanguage`
- [[Language]] — uses `Language`
- [[Symbol]] — uses `Symbol`
- [[PythonRoots]] — uses `project_of`
- [[TestKind]] — uses `TestKind`

## Used by

- [[Testmap Module]] — from `LANGUAGES`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap.rs`, `crates/cw-wiki/tests/testmap/c_cpp.rs`, `crates/cw-wiki/tests/testmap/csharp_go.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`, `crates/cw-wiki/tests/testmap/jvm.rs`, `crates/cw-wiki/tests/testmap/near.rs`

```sh
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

`PythonTests` is tested only through the Python cases of the test map integration files. They show that tests are named as `test_place` and `TestOrders::test_add`, that `conftest.py` and a class that is no `Test*` class give no tests, and that the pytest command that runs them is exact, with the tool wrapper `uv.lock` names. A project without pytest runs `unittest` by module name. Many tests run by file and then whole. A project below the root is entered first, and `poetry.lock` wraps the unittest line. A wrong command would fail those exact-string checks.

Left unprotected: a unittest file when the scan found no module symbol, which gives an empty command, the caching of project settings by folder, and a file that imports `pytest` in a project that names none. No test sets those up.

## Gotchas

- `command` gives an empty string for a unittest file when the scan found no module symbol.
- Project settings are cached by folder in `Env::py_projects`. A run of the map sees one answer for each folder.

## See also

- [[_index]]
- [[Python Module (testmap)]]
