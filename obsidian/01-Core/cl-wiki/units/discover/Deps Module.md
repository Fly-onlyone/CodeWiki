---
tags: [core, cl-wiki, module]
---

# Deps Module

> The last step of discovery: which unit depends on which.

## What it does

Once the units are known, CodeLore must say which unit depends on which. These links feed the crate flow note and the dependency views. This module is the last step of discovery. It reads each language's own declarations first (project references, `go.mod`, CMake links, `package.json`) and falls back to imports between files.

## Source

- `crates/cl-wiki/src/units/discover/deps.rs` — module `cl_wiki::units::discover::deps`

## How it works

`Ctx::link_units` runs the steps. `csharp_deps` reads `ProjectReference` elements of each `.csproj` and resolves the relative path to another unit's project. `go_deps` parses `go.mod` and matches `require` paths and `replace` entries to the Go modules of the repository, including replaces by a local path. `c_deps` follows CMake target links to other targets' units. Units found this way are collected in a `referencing` set and take their declared dependencies.

`js_deps` then adds package dependencies from `package.json` when the dependency name is another package of the repository. Last, `import_deps` adds an edge for each import between files of different units, but only for units that are not in `referencing`: a unit with declared dependencies is not guessed at from its imports. `link_units` also sets `c_tests` when CMake lists tests or a test file is C family.

## Items

- `fn csharp_deps(units: &Units) -> Vec<(usize, Vec<String>)>` — A C# project depends on the projects it references. One that names none, or whose file was not read, is read from its imports like the units of other languages.
- `fn go_deps(units: &Units, go_unit_paths: &[(usize, String)]) -> Vec<(usize, Vec<String>)>` — A Go module depends on the modules of the repository its `go.mod` requires, or replaces by a path of this machine.

## Depends on

- [[Units Module]] — uses `parent_dir`, `resolve_relative`
- [[Xml Module]] — uses `xml_attribute`, `xml_elements`
- [[Gomod Module]] — uses `parse_go_mod`
- [[Units]] — uses `Units`

## Used by

- [[cl-wiki]] — from `link_units`

## Tested by

- `crates/cl-wiki/src/manifests/tests.rs`
- `crates/cl-wiki/src/suites/tests.rs`
- `crates/cl-wiki/src/units/tests.rs`

```sh
cargo test -p cl-wiki --lib manifests::tests::
cargo test -p cl-wiki --lib suites::tests::
cargo test -p cl-wiki --lib units::tests::
```

## What the tests protect

The tests of unit discovery build small repositories and read the dependencies that come out. They hold that:

- a C# project depends on the projects it references, also when the path is written with `..` and backslashes;
- a C# project that references nothing depends on what its code imports;
- a Go module depends on the modules of the repository it `require`s or `replace`s by a folder, and one that names none is read from its imports;
- a CMake program depends on the library target it links.

The tests of manifests and suites build or use units but check no dependency link. Not checked: the packages a `package.json` names (`js_deps`), a `replace` that gives a version, self-references, the dropping of import edges for a unit that declares dependencies, and the flag `c_tests`.

## Gotchas

- A unit that declares dependencies on other units gets no import-based ones. A C# project that references nothing is read from imports like other languages. The `package.json` names are added on top, for every JavaScript unit.
- Self-references are dropped and names are deduplicated.
- A Go `replace` counts when its left side names a module of the repository, or its right side is a folder that holds one and gives no version.

## See also

- [[_index]]
- [[cl-wiki]]
