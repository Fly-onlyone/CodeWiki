---
tags: [core, cl-parse]
---

# GoModules

> The Go modules of a repository: the folder of each `go.mod` and the module path it declares.

## What it does

`GoModules` records each Go module of a repository as a pair: the folder holding its `go.mod` and the module path it declares. A repository can have several, for example in a `go.work` workspace. The Go parser and the scan use it to turn a file into a package name, and an import path into a folder.

## Source

- `crates/cl-parse/src/gomod.rs` — definition of `GoModules`

## How it works

`of` finds the module that holds a file: among modules whose folder is the root or contains the file's folder, the one with the longest folder wins, which is the nearest one above.

`package_of` builds the qualified package name for a file. It joins the module path and the folders below the module root, and runs every segment through `sanitize`, so `example.com/app/internal/store` becomes `example_com::app::internal::store`. A file outside any module is named from its own folder alone, and `""` at the root. This is the same form an import path turns into, so an import lands on the package it names.

`folder_of` goes the other way. Given an import path, it picks the module whose path is a prefix (longest wins) and returns the repository folder. It returns `None` for a path outside every module, such as a third-party import.

## Items

Declared as `pub struct GoModules`.

Members:

- `pub fn of(&self, file: &str) -> Option<&(String, String)>` — the module that holds `file`: the one whose folder is the nearest above it.
- `pub fn package_of(&self, file: &str) -> String` — the qualified name of the package that holds `file`: the module path then the folders below the module, every segment made safe. A file outside any module is named by its folder alone, or `""` at the root. This is what an import path of the package turns into, so an import names the package it finds.
- `pub fn folder_of(&self, import: &str) -> Option<String>` — the folder an import path names inside one of the modules, or `None` for a path outside all of them. The longest module path wins.

## Depends on

- [[Ident Module]] — uses `sanitize`

## Used by

- [[Lang Module]] — from `GoBuild`
- [[Scan Module]] — from `go_import_name`

## Tested by

5 tests inline in `crates/cl-parse/src/gomod.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

```sh
cargo test -p cl-parse --lib gomod::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test testmap
```

## What the tests protect

An inline test builds a `GoModules` by hand with a root module and a nested one, and checks `package_of` and `folder_of`:

- `package_of` turns a file into a safe, qualified package name: `main.go` at the root is `example_com::app`, and a file under `internal/store` adds the folders.
- The nearest `go.mod` wins: a file under the nested module is named from the nested module path.
- `folder_of` maps an import path to its folder, the module root to the empty folder, and a nested module's import to its own folder.
- A path outside every module gives `None`, and so does a path that only shares letters with a module path (`example.com/application`).
- With no module at all, a file is named by its folder, and a root file by `""`.

The tests of the wiki crate reach this type only through a whole scan. `crates/cl-wiki/tests/pipeline/languages_b.rs` scans a Go module with a root package and nested ones, and a `go.work` workspace where one module imports the other, and checks that the dependency between the two shows in the flow note. The Go test-map fixture, checked in `crates/cl-wiki/tests/testmap/csharp_go.rs`, has a module at the root and a second one in `tools/gen`; it checks that a package that imports another is linked to its tests and that the nested module's tests run from their own folder. One test in `crates/cl-wiki/tests/testmap/js_py.rs` maps that same fixture from a scan and from the index. The health, link, explanation and Python and JavaScript pipeline tests hold no Go module.

Left unprotected: `of` has no direct assertion, and the tie when two modules have equal folders is not tested. Neither is the claim that `package_of` and the name an import turns into stay equal when `sanitize` changes. A change to `sanitize` would pass these tests only if the fixtures hold no odd characters.

## Gotchas

- The longest match wins in both directions. A nested module with its own `go.mod` therefore takes its files away from the module above it.
- Matching is on whole path segments. A module `example.com/app` does not match `example.com/app2/x`.
- A repository without any `go.mod` gives an empty list, and every file then falls back to being named by its folder.
- Segments are made safe with `sanitize` from the [[Ident Module]]. The same function turns a Go import path into a name, so the two forms stay equal only while both use it.

## See also

- [[_index]]
- [[Gomod Module]]
