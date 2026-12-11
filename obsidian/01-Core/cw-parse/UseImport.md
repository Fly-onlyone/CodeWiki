---
tags: [core, cw-parse]
---

# UseImport

> One name brought into scope by a `use` declaration.

## What it does

A `UseImport` is one name that a file brings into scope: a Rust `use`, or an import in Python, TypeScript, Java, Kotlin, C# or Go. It records the module the import sits in, the path as written, the name it binds (the alias), and whether it is a glob (`*`) or a public re-export. The resolver uses these to follow a bare name in a call back to the file that defines it.

## Source

- `crates/cw-parse/src/rust.rs` — definition of `UseImport`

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

10 tests inline in `crates/cw-parse/src/rust.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/test_files.rs`, `crates/cw-wiki/tests/testmap/js_py.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`

```sh
cargo test -p cw-parse --lib rust::
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test test_files
cargo test -p cw-wiki --test testmap
```

## What the tests protect

`UseImport` is plain data, so it has no test of its own. It is held through the Rust extractor's test of `use` declarations and the import tests of the other extractors.

The Rust test parses a sample with braces, an alias, a glob and a `pub use`, and checks:

- A braced `use` becomes one `UseImport` for each name, with the full path.
- An `as` alias is the bound name, and the path keeps the original name.
- A glob import has `glob` set and its path is the module.
- A `pub use` has `public` set, so the resolver can follow a re-export.

The Python and TypeScript tests check the same fields for their imports: alias, glob and the relative-import path made absolute.

The `cw-wiki` tests only scan fixtures and check the wiki.

Left unprotected: the `external` field has no check in these tests. The step that rewrites an import of an outside package into a package name plus what the file takes (`link_imports`) is held only by scan tests that look at outside uses. An empty-alias import that binds nothing is checked in the Python test only by what it records, not by what the resolver does with it.

## Gotchas

- An empty `alias` for a non-glob import binds nothing. It only states that the file depends on the path.
- For a glob import the alias is empty and `glob` is true.
- `external` is empty both for repository code and for an import of just the package. For Rust it stays empty even for outside crates, because `path` already says it.
- `public` marks a re-export (`pub use`). The resolver follows those, so a name can be reached through a module that only re-exports it.

## See also

- [[_index]]
- [[Rust Module]]
