---
tags: [core, cl-parse]
---

# UseImport

> One name brought into scope by a `use` declaration.

## What it does

A `UseImport` is one name that a file brings into scope: a Rust `use`, or an import in Python, TypeScript, Java, Kotlin, C# or Go. It records the module the import sits in, the path as written, the name it binds (the alias), and whether it is a glob (`*`) or a public re-export. The resolver uses these to follow a bare name in a call back to the file that defines it.

## Source

- `crates/cl-parse/src/rust.rs` — definition of `UseImport`

## How it works

In Rust, `flatten_use` splits a `use a::{b, c as d}` into one `UseImport` for each name. In the other languages the extractor calls `Sink::import` for names that might be repository code, or `Sink::import_external` for a package that is certainly outside.

After parsing, `link_imports` in [[Lang Module]] checks each Python, Java, Kotlin, C# and Go import. Repository code stays as it is. A language's own library is dropped. An outside package is rewritten: `path` shrinks to the package name and `external` holds what the file takes from it, such as `adapters.HTTPAdapter` or `*`. Those rows later become the external-use facts in the index.

## Items

Declared as `pub struct UseImport`.

## Used by

- [[Lang Module]] — from `external`, `link_csharp`, `link_go`, `link_jvm`
- [[Resolve Module]] — from `World`, `use_line`
- [[Sink]] — from `import`, `import_external`
- [[Rust Module]] — from `flatten_use`
- [[ParsedFile]] — from `ParsedFile`

## Tested by

10 tests inline in `crates/cl-parse/src/rust.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/test_files.rs`, `crates/cl-wiki/tests/testmap/js_py.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/links.rs`

```sh
cargo test -p cl-parse --lib rust::
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test test_files
cargo test -p cl-wiki --test testmap
```

## What the tests protect

`UseImport` is plain data, so no test targets it alone. The Rust extractor's inline test of `use` declarations holds the shape: a braced `use` becomes one `UseImport` for each name with its full path, and a glob import has `glob` set with the module as its path.

The `cl-wiki` tests reach this type only through whole scans. The pipeline tests (`crates/cl-wiki/tests/pipeline.rs` and `crates/cl-wiki/tests/pipeline/explained.rs`) scan a fixture whose binary writes `use engine::book::OrderBook;` and whose book module writes `use crate::pricing::Price;`. They check that the generated notes link to the types those imports name, and that every link of the vault resolves. One test checks that an integration note for an outside crate lists each file that imports a name from it, so the outside use of a Rust `use` is held too. The part `crates/cl-wiki/tests/pipeline/js_python_units.rs` indexes JavaScript, TypeScript and Python projects and checks that imports through tsconfig aliases and a Python `src` layout still link to the file that defines the name. The test-map tests, among them `crates/cl-wiki/tests/testmap/js_py.rs`, follow imports from a test file to the code it reaches. The health tests need a braced Rust import to work: a binary crate writes `use shapes::{Shape, Square}`, and if those names did not resolve, `Square` and `Shape` would be reported as dead code. The briefing and test-file tests scan small crates as setup and assert nothing about imports.

Left unprotected: the `external` field has no direct check; the rewrite of an outside package into a package name plus what the file takes is only seen through scan results. The `public` flag of a re-export and an alias import in the non-Rust languages are not asserted field by field.

## Gotchas

- An empty `alias` for a non-glob import binds nothing. It only states that the file depends on the path.
- For a glob import the alias is empty and `glob` is true.
- `external` is empty both for repository code and for an import of just the package. For Rust it stays empty even for outside crates, because `path` already says it.
- `public` marks a re-export. In Rust any visibility modifier sets it, so `pub(crate) use` counts like `pub use`. The resolver follows those, so a name can be reached through a module that only re-exports it.
- `use a::b::{self}` binds `b`: the trailing `self` is dropped from the path.

## See also

- [[_index]]
- [[Rust Module]]
