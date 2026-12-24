---
tags: [core, cl-parse, module]
---

# Ident Module

> Names made from paths: a folder or a file name as a segment of a qualified name.

## What it does

Turns a folder or file name into a piece of a qualified name. Qualified names join their pieces with `::`, so a piece must not hold dots, dashes or slashes. Every language parser and build-file reader needs this, so it lives in a module of its own and none of them has to import another parser for it.

## Source

- `crates/cl-parse/src/ident.rs` — module `cl_parse::ident`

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

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`
- and 5 more

```sh
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

`sanitize` has no test of its own: the file holds no inline test, and no test file calls it by name. It is reached only through its callers:

- The inline tests of the Go module reader check names such as `example_com::app` and `example_com::gen::cmd`, which exist only because `sanitize` turned dots and slashes into underscores. The Go, Kotlin and Python readers have their own tests for the names they make.
- The scan tests of the wiki crate (pipeline, test map) run Go, Kotlin, C, C++, Java, C#, Python and JavaScript repositories through a whole scan. The Go fixtures, whose module path `example.com/app` carries dots, link a package to its tests through the sanitized name, and the Python and React pipeline cases name modules from folders. A module name that came out wrong would show there as a missing or misnamed note or a broken link.
- The briefing, health, test-file, link and explanation tests scan Rust fixtures or only drive the submit path. Rust module names come from file paths without this function, so these tests do not reach its rules.

So a failing test tells you that some module name changed, not which rule of `sanitize` did it.

Left unprotected: the rules themselves. Nothing asserts that `my-pkg.v2` gives `my_pkg_v2`, that non-ASCII letters stay, that case is kept, or that an empty segment stays empty. The same-length promise and the fact that two names can collide are also unchecked. A change that keeps ASCII fixtures working, such as dropping non-ASCII letters or trimming underscores, would not be noticed. Since every language reader shares the function, such a change moves names across all of them.

## Gotchas

- It is one for one: two different names can give the same result (`a-b` and `a.b` both give `a_b`), and the text is not shortened or checked.
- It does not change case, and it keeps non-ASCII letters, since the test is `is_alphanumeric`.
- An empty segment stays empty.

## See also

- [[_index]]
- [[cl-parse]]
