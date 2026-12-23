---
tags: [core, cl-wiki, module]
---

# Deps Module

> The last step of discovery: which unit depends on which.

## What it does

Once the units are known, CodeWiki must say which unit depends on which. These links feed the crate flow note and the dependency views. This module is the last step of discovery. It reads each language's own declarations first (project references, `go.mod`, CMake links, `package.json`) and falls back to imports between files.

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

## Gotchas

- A unit that declares dependencies gets no import-based ones. A C# project that references nothing is read from imports like other languages.
- Self-references are dropped and names are deduplicated.
- Go `replace` entries count only when they point to a path inside the repository.
- No test file reaches this code within three steps, as the index sees it.

## See also

- [[_index]]
- [[cl-wiki]]
