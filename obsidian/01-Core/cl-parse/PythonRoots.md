---
tags: [core, cl-parse]
---

# PythonRoots

> The Python projects of a repository and their import roots.

## What it does

Holds the Python projects of a repository and the import roots of each. Given the path of a Python file, it says which dotted module that file defines, for example `shop::cart`, and whether the file is a package (`__init__.py`). The scanner uses this so that `import shop.cart` finds the right file. Roots are described in [[Pyroots Module]].

## Source

- `crates/cl-parse/src/pyroots.rs` — definition of `PythonRoots`

## How it works

`read` first finds every folder that holds a build file (`pyproject.toml`, `setup.py` or `setup.cfg`). For each such project it collects roots: a `src` folder that holds `.py` files, plus whatever the three build files declare. Duplicates and the project folder itself are left out.

`project_of` finds the nearest project folder above a file. `module` then picks the declared root with the longest folder that holds the file, drops the folders above that root, and joins the rest with `::`. A root prefix comes first. With no declared root, the name starts at the outermost folder with an `__init__.py`; failing that, at the project folder; failing that, at the repository root, minus a leading `src` or `lib`. A file `__init__.py` names its folder and the second value is true. `in_package` is a plain check: does a folder between the file and the root hold an `__init__.py` or `.pyi`?

## Items

Declared as `pub struct PythonRoots`.

Members:

- `pub fn read(paths: &[String], read: &dyn Fn(&str) -> Option<String>) -> Self` — read the build files among `paths` through `read`.
- `pub fn project_of(&self, path: &str) -> Option<&str>` — the folder of the nearest build file above `path`, `""` for the repository root.
- `pub fn in_package(files: &HashSet<&str>, path: &str) -> bool` — true when a folder between `path` and the repository root has an `__init__.py`: the file is part of a regular package.
- `pub fn module(&self, files: &HashSet<&str>, path: &str) -> (String, bool)` — module a Python file defines, and whether the file is a package (`__init__.py`).

## Depends on

- [[Pyroots Module]] — uses `BUILD_FILES`, `SourceRoot`, `pyproject_roots`, `root`
- [[Jsbuild Module]] — uses `ancestors`, `join`, `parent_dir`
- [[Ident Module]] — uses `sanitize`

## Used by

- [[Discover Module]] — from `Ctx`, `group_key`, `new`
- [[Scan Module]] — from `Scan`, `read`
- [[Testmap Module]] — from `Env`, `gather`
- [[PythonTests]] — from `project_dir`

## Tested by

4 tests inline in `crates/cl-parse/src/pyroots.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`, `crates/cl-wiki/tests/testmap/c_cpp.rs`, `crates/cl-wiki/tests/testmap/csharp_go.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cl-parse --lib pyroots::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

The four inline tests in `crates/cl-parse/src/pyroots.rs` build a `PythonRoots` from lists of file paths and build-file texts, then ask `module` for the name of a file. Most of what `PythonRoots` promises is held there.

They hold in place:

- A `src` folder in a project is a root with no `__init__.py`; files beside it are named from the project folder.
- Roots declared by each supported build file give the module name that starts below the root, and a prefixed root puts its prefix first.
- A `setup.py` whose root is computed in code is not followed: the file falls back to a folder-based name.
- With no build file, the outermost folder with an `__init__.py` starts the name, and a `lib` or `src` at the top is dropped.
- `in_package` tells a regular package from a namespace folder, and a top-level file is in none.

The pipeline tests in `crates/cl-wiki/tests/pipeline/js_python_units.rs` run a whole scan over a Python `src` layout and check that it is one unit whose imports resolve, and that an explained module keeps its note when a build file changes its module path. The test map tests in `crates/cl-wiki/tests/testmap/js_py.rs` use a `uv` `src` layout and a `poetry` project below the root, and check that a change reaches their tests. A scan test in `crates/cl-parse/src/scan/tests/python.rs` checks that absolute imports resolve from the roots. The health tests scan Rust fixtures only.

Left unprotected: `project_of` is only used through `module`, so two nested projects or two build files in one folder are not tested. The `__init__` name for a file with no segments, odd folder names, and a `.pyi` file counting as an init are not checked.

## Gotchas

- `module` never returns an empty name. A file with no segments is named `__init__`.
- Segments go through `sanitize` from [[Ident Module]], so odd characters in folder names become safe ones.
- A repository with no build file still works, through the fallback rule.

## See also

- [[_index]]
- [[Pyroots Module]]
