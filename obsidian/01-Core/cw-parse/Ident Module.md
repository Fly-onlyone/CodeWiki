---
tags: [core, cw-parse, module]
---

# Ident Module

> Names made from paths: a folder or a file name as a segment of a qualified name.

## What it does

Every parser and build-file reader uses it, so it stands apart from all of them.

## Source

- `crates/cw-parse/src/ident.rs` — module `cw_parse::ident`

## How it works

1. `parse_go` in [[Go Module]] and `guess_package_name` in [[Gomod Module]], and 4 more, call `sanitize`.

## Items

- `pub(crate) fn sanitize(segment: &str) -> String` — make a path component usable as a name segment.

## Used by

- [[Lang Module]] — from `csharp_default_namespace`, `java_default_package`, `link_go`, `ts_module`
- [[Kotlin Module]] — from `clean`, `parse_kotlin`
- [[Cfamily Module]] — from `module_name`
- [[Go Module]] — from `parse_go`
- [[Gomod Module]] — from `guess_package_name`
- [[GoModules]] — from `package_of`
- [[PythonRoots]] — from `module`

## See also

- [[_index]]
- [[cw-parse]]
