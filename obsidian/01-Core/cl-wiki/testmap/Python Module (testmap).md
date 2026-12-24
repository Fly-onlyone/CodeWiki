---
tags: [core, cl-wiki, module]
---

# Python Module (testmap)

> Python tests: pytest, and unittest where a project needs no pytest.

## What it does

Teaches the test map about Python tests. It runs pytest when the project names it or when its tests need it, and `python -m unittest` otherwise.

A test file is `test_*.py`, `*_test.py`, or any file under a `tests` or `test` folder. `conftest.py` is support and holds no test. A test is a function `test_*`, a method `test_*` of a class `Test*`, or a method `test_*` of a class that derives from a `unittest.TestCase` (any base whose name ends in `TestCase`, also through a base class of the same file).

The project's own tool wraps the command when its files say which: `uv run`, `poetry run`, `pdm run` or `hatch run`.

## Source

- `crates/cl-wiki/src/testmap/python.rs` — module `cl_wiki::testmap::python`

## How it works

`read_project` walks from the project folder up through its ancestors. It marks the project as naming pytest when it finds `pytest.ini`, a `conftest.py`, a `[pytest]` section in `tox.ini`, `[tool:pytest]` in `setup.cfg`, `[tool.pytest` in `pyproject.toml`, or the whole word `pytest` (`word`) in `pyproject.toml`, `setup.cfg`, `setup.py`, `Pipfile` or the requirements files. It picks a command prefix from `uv.lock`, `poetry.lock`, `pdm.lock` or hatch environments. The nearest prefix wins.

When nothing names pytest, `needs_pytest` looks at every test file of the project. One that imports `pytest`, or holds a test outside a `TestCase` class, makes the whole project need it, because unittest would run nothing there and report success. Such a project runs `python -m pytest`; one that names pytest runs `pytest`. Results are kept per folder in `Env::py_projects`.

[[PythonTests]] builds the command. For pytest it uses ids like `path::Class::test`. Past 8 ids it names the file. For unittest it uses the dotted module name from the scan, `pkg.mod.Class.method`.

`is_unittest_class` reads the bases from the class signature and follows a base of the same file up to 4 levels. `split_command` and `words` read a command back into a head and arguments, so many files can be merged into one run. `file_of` and `unittest_module` turn an id back into its file or module.

## Items

- `const MAX_NAMES: usize` — more tests than this in one run and the run names the files instead; more files than `MAX_FILES` and it runs the whole project.
- `enum Pytest` — whether the tests of a project run with pytest.
- `pub(super) struct PyProject` — what a project says about how its tests run.
- `pub(super) fn is_test_path(path: &str) -> bool` — true for a file of Python test code: `test_*.py`, `*_test.py`, anything under a folder named `tests` or `test`, and `conftest.py` (support).
- `fn word(text: &str, needle: &str) -> bool` — private function, returns `bool`; called by `read_project`.
- `fn read_project(env: &Env, dir: &str) -> PyProject` — what the files at and above `dir` say about the project's tests.
- `fn needs_pytest(env: &Env, path: &str) -> bool` — true for a test file unittest cannot run whole: it imports `pytest`, or holds a test that is no method of a `TestCase` class.
- `fn quote(path: &str) -> String` — A path as one shell argument.
- `fn is_unittest_class(symbols: &[Symbol], class: &Symbol, depth: usize) -> bool` — true when the class `name` of the file's symbols derives from a `unittest.TestCase`, directly or through a class of the same file.
- `fn class_of<'s>(symbols: &'s [Symbol], symbol: &Symbol) -> Option<&'s Symbol>` — the class of the file's symbols whose method `symbol` is.
- [[PythonTests]] — struct
- `fn unique(items: Vec<String>) -> Vec<String>` — private function, returns `Vec<String>`; called by `PythonTests::commands`.
- `fn file_of(arg: &str) -> String` — the file of a pytest id, as written (quotes kept).
- `fn unittest_module(arg: &str) -> String` — the module of a unittest id `pkg.mod.Class.method`.
- `pub(super) fn words(command: &str) -> Vec<String>` — the words of a command, a double-quoted word kept whole with its quotes.
- `fn split_command(command: &str) -> Option<(String, bool, Vec<String>)>` — A command written by `PythonTests::command` as its head (everything up to and including the runner), whether the runner is unittest, and its arguments.
- `pub(super) type Projects = HashMap<String, PyProject>` — what `Env::py_projects` keeps: a project folder and what it says.

And 1 more private item with no comment.

## Depends on

- [[Testmap Module]] — uses `Env`, `join_path`, `symbols_of`
- [[PythonTests]] — uses `name_of`, `project_dir`
- [[Jsbuild Module]] — uses `ancestors`
- [[Symbol]] — uses `Symbol`

## Used by

- [[PythonTests]] — from `command`, `commands`, `is_test_file`, `name_of`
- [[Testmap Module]] — from `Env`
- [[Js Module]] — from `split_files`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`, `crates/cl-wiki/tests/testmap/jvm.rs`, `crates/cl-wiki/tests/testmap/near.rs`

```sh
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

This module has no inline tests. The Python tests of the map build fixture projects and check the exact commands.

They hold that `conftest.py` is support and holds no test, that a method of a class that is no `Test*` class is not collected, and that these tests count as integration tests. A project that names pytest and has `uv.lock` gets one `uv run pytest` line with node ids. A project whose tests are all `TestCase` methods runs `python -m unittest` by module name, also through a base class of the same file. One test function or plain `Test*` class in another file turns the whole project to `python -m pytest`. Many unittest files are named, never left to discovery. Many pytest tests are named by file, and with many files the whole project runs. A project below the root is entered with `cd` first, and `poetry.lock` gives `poetry run`.

A shared test checks that the map from a scan equals the map from the index, on a Python fixture too.

Left unprotected here: the `pdm run` and `hatch run` wrappers, the reading of `tox.ini`, `setup.cfg` and `Pipfile` as signs of pytest, an `import pytest` as the only reason, and the quoting of odd paths.

## Gotchas

- The need for pytest is decided for the whole project, not for one file.
- Past 8 names a run names the files or modules. Past 8 files a pytest run takes the whole project. A unittest run keeps its module names.
- A unittest name is the module's dotted name as the scan gave it, so the package must be importable from the project folder.
- Unittest runs only methods of `TestCase` classes.
- A project below the root gets `cd <folder> &&` in front, and paths as that folder sees them.

## See also

- [[_index]]
- [[cl-wiki]]
