---
tags: [core, cw-parse]
---

# ParsedFile

> `ParsedFile` struct defined in `cw_parse::rust`.

## What it does

`ParsedFile` is what a language extractor hands back for one source file. It is a bundle of lists: the symbols declared, the `use` imports, the calls, the impl and inheritance facts, the module declarations, the type mentions and the value mentions. It is plain data, with no behavior. The extractors for every language return this one shape, so everything after them works the same for every language.

## Source

- `crates/cw-parse/src/rust.rs` — definition of `ParsedFile`

## How it works

An extractor fills the lists while it walks one syntax tree. [[Scan Module]] collects one `ParsedFile` per file and keeps the symbols; when `has_errors` is set it adds the path to `files_with_errors`. [[Lang Module]] then rewrites the imports of the Python, Java, Kotlin, C# and Go files. After that the [[Resolver]] reads all the files together. It matches each call, type mention and import to a known symbol and produces the edges of the graph.

The lists hold raw, unresolved paths as they were written in the source. For example a call stores the path segments of the callee and the module it was made in. Name lookup is the Resolver's job, not the extractor's.

A symbol in the list carries its attributes in `attrs`. The Rust extractor adds the marker `CFG_TEST_ATTR` (`cfg(test)`) next to `cfg` on an item that is compiled only for tests, such as `#[cfg(test)]` or `#[cfg(all(test, windows))]`. `#[cfg(not(test))]` does not get it.

## Items

Declared as `pub struct ParsedFile`.

## Depends on

- [[Rust Module]] — uses `CallSite`, `ImplFact`, `ModDecl`, `TypeRef`
- [[Symbol]] — uses `Symbol`
- [[UseImport]] — uses `UseImport`

## Used by

- [[cw-parse]] — from `resolve`, `resolve_calls`, `resolve_impls`, `resolve_mods`
- [[C Module]] — from `calls`, `kinds`, `parse`, `parse_c`
- [[Typescript Module]] — from `call_order`, `parse_typescript`, `parse_typescript_with`, `parsed`
- [[Cfamily Module]] — from `includes_of`, `merge`, `merged`, `rename_facts`
- [[Csharp Module]] — from `call_order`, `parse_csharp`, `parsed`, `symbol`
- [[Go Module]] — from `parse`, `parse_go`, `symbol`
- [[Kotlin Module]] — from `parse_kotlin`, `parsed`, `symbol`
- [[Scan Module]] — from `Scan`, `parse_other`, `take_symbols`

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

`ParsedFile` has no logic of its own. The tests that matter are the ones in the Rust extractor, which fills every list of it from a sample source.

They hold in place:

- Symbols come back with the right kind, visibility, doc text, signature and attributes. A private item stays private, a `pub(crate)` item is crate-visible, and the `cfg(test)` marker lands only on items compiled for tests, never on `cfg(not(test))` or a feature that merely has `test` in its name.
- `use` lines are flattened to one import per name, with aliases, glob imports and `pub use` kept.
- Calls keep their path, whether they were method calls, the enclosing type, and the place where they stand. Calls and value uses inside macros are recorded, and a name after a dot is never taken for a value.
- Impl facts, module declarations, type mentions and the values a constant uses are recorded.
- Broken source still gives the symbols before the error and sets `has_errors`.

The scan tests in `crates/cw-parse/src/scan/tests/` assert for each language that clean fixtures leave `files_with_errors` empty. The `cw-wiki` tests reach this type through a full scan. The health tests lean on the lists most: their dead-code fixtures expect a method called on a field receiver, a call inside `format!`, a constant read by another constant and a local item in a function to count as used. A list that lost one of these facts would report live code as dead. The test-map tests, such as those in `crates/cw-wiki/tests/testmap/js_py.rs`, rely on the same lists to link a test file to the code it imports.

Left unprotected: nothing checks that the other extractors fill the lists the same way, apart from their own samples, or that a list stays empty for a language that never fills it.

## Gotchas

- `has_errors` is true when the parser met syntax errors. The facts are then probably incomplete, and the scan lists such files in `files_with_errors`.
- The struct derives `Default`, and extractors start from the default and set `has_errors` only. Every list starts empty.
- Nothing here is checked against the code that was parsed. A name in a list can point to something that does not exist, and the Resolver simply finds no match.
- A file that is gone when the scan comes to read it, or that a folder replaced, never reaches an extractor, so no `ParsedFile` exists for it.

## See also

- [[_index]]
- [[Rust Module]]
