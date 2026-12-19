---
tags: [core, cw-parse, module]
---

# Gradle Module

> Gradle's version catalog, `gradle/libs.versions.toml`, read as TOML.

## What it does

Reads Gradle's version catalog, `gradle/libs.versions.toml`, so the scanner knows which JVM libraries a project asks for and at which version. A Kotlin or Java build script names a library by an alias such as `libs.kotlinx.coroutines.core`. The catalog is the only place that links that alias to a group, a name and a version. Only the default catalog, named `libs`, is read.

## Source

- `crates/cw-parse/src/gradle.rs` — module `cw_parse::gradle`

## How it works

`parse_version_catalog` parses the text as TOML, then walks the `[libraries]` table. Each entry has one of two shapes. A string `group:name:version` is split on colons. A table gives `module` (`group:name`), or `group` plus `name`. The version may be a plain string, a table holding `require`, `strictly` or `prefer` (first one found wins), or `version.ref`, which names a key of `[versions]`. The result is a list of `CatalogLibrary` values. `accessor` turns the alias into the script name by replacing `-` and `_` with dots under the `libs.` prefix. `jvm_requirement` in [[Manifests Module]] is the caller.

## Items

- `pub struct CatalogLibrary` — one entry of the `[libraries]` table.
- `pub fn parse_version_catalog(text: &str) -> Vec<CatalogLibrary>` — the libraries of a version catalog. A text that is no TOML gives none.

## Used by

- [[Manifests Module]] — from `jvm_requirement`

## Tested by

1 test inline in `crates/cw-parse/src/gradle.rs`.

- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cw-parse --lib gradle::
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

An inline test feeds a version catalog to `parse_version_catalog` and checks each entry form:

- A `module = "group:name"` entry, a `group` plus `name` entry and a plain `group:name:version` string all give the right group, name and version.
- A version can be a `version.ref` that names a key of `[versions]` (a plain string or a `strictly` table), a `version = { require = ... }` table, or an inline string.
- An entry with no version, or a `version.ref` that names a missing key, gets an empty version.
- `accessor` turns the alias `kotlinx-coroutines-core` into `libs.kotlinx.coroutines.core`.
- `[plugins]` entries are not libraries, and text that is not TOML gives an empty list.

The wiki pipeline tests run a Kotlin Gradle repository with a `gradle/libs.versions.toml` through a whole scan (the case is in `crates/cw-wiki/tests/pipeline/languages_a.rs`). Its build script uses the alias `libs.slf4j.api`, and the test checks that the integration note for `org.slf4j` shows version `2.0.9`, so the catalog reaches the written notes through `jvm_requirement`. The explanation and JavaScript and Python unit tests that also reach this code do not exercise the catalog.

Left unprotected: the `prefer` version key, an entry that has no readable group and name (skipped), and a catalog with a name other than `libs`, which this reader does not take. No test shows what happens with a BOM-managed entry beyond the empty version.

## Gotchas

- Text that is not valid TOML gives an empty list, with no error.
- An entry with no readable group and name is skipped.
- The version stays empty when the catalog gives none (a BOM decides it), when a `version.ref` names a missing key, or when the version table has none of the three known keys.
- Plugins in `[plugins]` are ignored.

## See also

- [[_index]]
- [[cw-parse]]
