---
tags: [core, cw-wiki]
---

# Unit

> One top-level part of the repository.

## What it does

Describes one top-level part of a repository: a Rust crate, a Python package or project, a JavaScript or TypeScript package, a Java or Kotlin build module, a C# project, a Go module, or a C or C++ target. All units have the same fields, so the planner and the renderer need no special case per language. A unit gets one crate note and one folder under `01-Core`.

## Source

- `crates/cw-wiki/src/units.rs` — definition of `Unit`

## How it works

[[Units Module]] fills the fields in `discover`. The `name` is a stable key, unique in the repository, from which note ids are made. The `package` is the name shown to readers. The `slug` is the safe folder and tag name. `dir` is the folder of the unit, empty for the repository root. `description`, `deps` (names of units and outside packages it depends on), `has_lib` and `has_bin` describe what the unit builds, and `language` says which language it is.

`root` is the module every other module of the unit nests in, and `strip` says how many leading path segments carry no meaning inside the unit. `manifests` lists build files, the main one first, with their text; the text is empty when the file was not read. `lock` holds the lock file apart, so it does not count among the files a note describes; for a Gradle module with Kotlin files it is the version catalog. `entries` lists the symbols where execution starts, each marked when it is the unit's one obvious way in, and `scripts` the script names from `package.json`. `pm` names the package manager of a JavaScript unit. `tests` is true when the unit is a project of tests. `is_rust` tells the language.

`declares` returns the manifests that mention a package name as a whole word, ignoring case. A letter, a digit, `_` or `-` next to the name makes it part of a longer word. [[Units]] holds the list and finds the unit of a symbol or a file.

## Items

Declared as `pub struct Unit`.

Members:

- `pub fn is_rust(&self) -> bool` — public method, returns `bool`; called by `RenderCtx::render_crate`, `Units::all_rust`.
- `pub fn declares(&self, package: &str) -> Vec<&str>` — true when a build file of the unit mentions `package` as a whole word.

## Depends on

- [[Units Module]] — uses `Entry`, `Manifest`
- [[Jsbuild Module]] — uses `PmInfo`
- [[Language]] — uses `Language`

## Used by

- [[Manifests Module]] — from `c_unit`, `cargo`, `central_version`, `cfamily`
- [[Commands Module]] — from `c_commands`, `dotnet_commands`, `go_commands`, `java_commands`
- [[cw-wiki]] — from `render_crate`, `render_crate_flow`, `render_operations`, `render_type`
- [[Units]] — from `Units`, `all_rust`, `by_name`, `of_file`
- [[Stages Module]] — from `build_note`, `module_notes`, `owners`
- [[Repo]] — from `module_count`, `top_modules`, `unit_of`
- [[Suites Module]] — from `unit`, `units`
- [[Discover Module]] — from `add_crates`, `add_group`

## Tested by

20 tests inline in `crates/cw-wiki/src/units.rs`.

- [[Tests of codelore (hook.rs)]] — `crates/codelore/tests/hook.rs`
- [[Tests of codelore]] — `crates/codelore/tests/plugins.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`
- and 3 more

```sh
cargo test -p cw-wiki --lib units::tests::
cargo test -p codelore --test hook
cargo test -p codelore --test plugins
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

`Unit` is a plain data type, so no test is aimed at it. It is held through the inline tests of the units module, which build units from small file lists for each language and check the fields that come out: that a Go module, a C# project, a Gradle module of Java and Kotlin, and a CMake target each become one unit with the right name, root and manifests, that files without a build file are grouped by folder or namespace, that a vendored tree gets no unit, and that `declares` matches a package name as a whole word only. Names and slugs are checked to be safe in paths and tags.

The pipeline suites reach units through the whole generator, so they show that units end up as crate notes, suite notes and test commands, and that notes follow their unit when its folder changes, also for an explained Python module whose module path changes. The plugin, hook, explanation and briefing suites only generate a wiki on a small fixture (the hook tests run the real program on a demo crate), so they would fail if a unit were missing, but they check nothing about how its fields are filled.

Left unprotected: `declares` is checked only on a few strings and never against a comment that names a package. The `lock`, `pm` and `scripts` fields are checked for the languages whose fixtures fill them. The rule that a test project becomes a unit marked `tests` is held for C# only.

## Gotchas

- `root` can be `None`. The planner then picks the largest top modules to stand for the unit.
- `declares` is a text match, not a parse. It cannot tell a dependency from a comment that names it. A name that is part of a longer dashed or underscored name does not match.
- `manifests` text is empty when the file was not read.
- A unit with `tests` set has no notes about its code. Its files count as test code.
- `lock` and `pm` are `None` for most units. Only some languages fill them; `pm` is only for JavaScript and TypeScript units with a `package.json`.
- One unit never mixes language families, but Java and Kotlin share a unit, and C and C++ share one.

## See also

- [[_index]]
- [[Units Module]]
