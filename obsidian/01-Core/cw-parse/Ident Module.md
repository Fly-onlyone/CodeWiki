---
tags: [core, cw-parse, module]
---

# Ident Module

> Names made from paths: a folder or a file name as a segment of a qualified name.

## What it does

Turns a folder or file name into a piece of a qualified name. Qualified names join their pieces with `::`, so a piece must not hold dots, dashes or slashes. Every language parser and build-file reader needs this, so it lives in a module of its own and none of them has to import another parser for it.

## Source

- `crates/cw-parse/src/ident.rs` — module `cw_parse::ident`

## How it works

`sanitize` goes through the characters of the text. It keeps letters, digits and `_`, and replaces every other character with `_`. The result has the same number of characters as the input. For example, `my-pkg.v2` becomes `my_pkg_v2`. The Go, Go module, Kotlin, C-family and Python readers, and the shared language code, call it when they make a module name from a path.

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

## Gotchas

- It is one for one: two different names can give the same result (`a-b` and `a.b` both give `a_b`), and the text is not shortened or checked.
- It does not change case, and it keeps non-ASCII letters, since the test is `is_alphanumeric`.
- An empty segment stays empty.

## See also

- [[_index]]
- [[cw-parse]]
