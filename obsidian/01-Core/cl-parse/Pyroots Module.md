---
tags: [core, cl-parse, module]
---

# Pyroots Module

> Where Python's import names start: the folders an absolute import is taken from, read from the build files (`pyproject.toml`, `setup.cfg`, `setup.py`) and never run.

## What it does

Finds where Python's import names start. In Python, `import shop.cart` means a folder `shop` inside some root folder. If the scanner guesses the wrong root, imports link to the wrong file. This module reads the build files (`pyproject.toml`, `setup.cfg`, `setup.py`) as data, never runs them, and lists the roots they declare. Supported forms include setuptools `where` and `package-dir`, setup.cfg `package_dir`, Poetry `packages` with `from`, Hatch wheel `packages` and `sources`, PDM `package-dir` and maturin `python-source`. A `src` folder with `.py` files under a project is always a root. A folder below a root counts as part of the dotted path even with no `__init__.py` (PEP 420, the namespace package).

## Source

- `crates/cl-parse/src/pyroots.rs` — module `cl_parse::pyroots`

## How it works

[[PythonRoots]] calls `pyproject_roots`, `setup_cfg_roots` and `setup_py_roots` for each build file. Each parser turns a declared path into a `SourceRoot` through `root`, which joins it to the project folder with `join_norm` (from [[Jsbuild Module]]) and gives `None` if the path climbs out of the repository. A root may carry a prefix: `shop = "lib/shop_impl"` puts the files of `lib/shop_impl` under the package name `shop`. `setup_cfg_roots` reads INI by hand, including continued lines. `setup_py_roots` looks for the literal text `package_dir` followed by `{"": "src"}` and for `where="src"`.

`project_name` is a separate helper. It returns `[project] name`, else `[tool.poetry] name`, from a `pyproject.toml`. This module makes no module names itself: the `sanitize` step on folder names happens in [[PythonRoots]].

## Items

- `const BUILD_FILES: [&str; 3]` — build files that make a folder a Python project.
- `struct SourceRoot` — A folder that import names start at.
- [[PythonRoots]] — the Python projects of a repository and their import roots.
- `pub fn project_name(text: &str) -> Option<String>` — the name a `pyproject.toml` gives its project: `[project] name`, else `[tool.poetry] name`.
- `fn strings(value: Option<&toml::Value>) -> Vec<String>` — A TOML value that is a string or a list of strings.
- `fn root(dir: &str, below: &str) -> Option<SourceRoot>` — private function, returns `Option<SourceRoot>`; called by `PythonRoots::module`, `PythonRoots::read`, `pyproject_roots`, `setup_cfg_roots` and 1 more.
- `fn get<'a>(value: &'a toml::Value, path: &[&str]) -> Option<&'a toml::Value>` — private function, returns `Option<&'a toml::Value>`; called by `project_name`, `pyproject_roots`.
- `fn pyproject_roots(dir: &str, text: &str) -> Vec<SourceRoot>` — private function, returns `Vec<SourceRoot>`; called by `PythonRoots::read`.
- `fn setup_cfg_roots(dir: &str, text: &str) -> Vec<SourceRoot>` — `package_dir` and `[options.packages.find] where` of `setup.cfg`.
- `fn setup_py_roots(dir: &str, text: &str) -> Vec<SourceRoot>` — the literals `package_dir={"": "src"}` and `where="src"` of a `setup.py`. A path computed in code is not followed.

## Depends on

- [[Jsbuild Module]] — uses `join_norm`

## Used by

- [[PythonRoots]] — from `PythonRoots`, `module`, `read`
- [[Discover Module]] — from `own_name`

## Tested by

4 tests inline in `crates/cl-parse/src/pyroots.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`
- and 4 more

```sh
cargo test -p cl-parse --lib pyroots::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The inline tests feed small sets of file paths and build-file texts to `PythonRoots` and check the module name each Python file gets.

They hold in place:

- A `src` folder under a build file is a root even with no `__init__.py`, and files beside `src` are named from the project folder.
- Each of these forms gives the right root: setuptools `where` and `package-dir` (with a prefixed root such as `shop = "lib/impl"`), Poetry `packages` with `from`, Hatch wheel `packages`, `setup.cfg` `package_dir` and `[options.packages.find]`, and a literal `package_dir` in `setup.py`.
- A `setup.py` whose path is computed in code is not followed, and the file falls back to the folder-based name.
- With no build file, the older rule stands, and a folder with an `__init__.py` below a project folder starts the name.
- `in_package` tells a regular package from a namespace folder.

The pipeline tests go further through a whole scan. In `crates/cl-wiki/tests/pipeline/js_python_units.rs`, a Python `src` layout without init files is one unit whose imports resolve, and an explained module survives the change of its module path when a build file appears. `crates/cl-wiki/tests/pipeline/languages_a.rs` scans a package with a `pyproject.toml` and a mixed Rust and Python repository. The test-map tests in `crates/cl-wiki/tests/testmap/js_py.rs` use a `src` layout with `uv.lock` and a project below the root with `poetry.lock`. The health, link and test-file tests scan fixtures without Python, and the C, C++, C# and Go test-map files do not touch this module.

Left unprotected: `project_name` has no direct test that I found. An invalid `pyproject.toml` that must give no roots, a path that climbs out of the repository, PDM and maturin settings, `sources` of Hatch, and unusual `setup.cfg` spacing are not checked.

## Gotchas

- `setup.py` is read as text. A path computed in code is not followed.
- A pyproject that is not valid TOML gives no roots, with no error.
- The project's own folder is the default and is not listed as a root.
- A file under no declared root falls back to the older rule: the outermost folder with an `__init__.py`, else the project folder, else the repository root minus a leading `src` or `lib`.

## See also

- [[_index]]
- [[cl-parse]]
