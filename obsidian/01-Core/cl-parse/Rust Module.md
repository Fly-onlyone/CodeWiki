---
tags: [core, cl-parse, module]
---

# Rust Module

> Rust symbol and fact extraction.

## What it does

This module reads one Rust source file and returns a [[ParsedFile]]. It also defines the fact types that every language shares: [[UseImport]], `CallSite`, `ImplFact`, `ModDecl`, `TypeRef` and `ValueRef`. It runs on the tree-sitter syntax tree and is written against the node names in the grammar's `node-types.json`. No query files are used.

## Source

- `crates/cl-parse/src/rust.rs` — module `cl_parse::rust`

## How it works

`parse_rust` takes the file path, the qualified module path the file defines (such as `cl_core::hash`) and the text. It parses the file and walks the top-level items with `visit_item`.

For each function, struct, enum, union, trait, impl, `mod`, `use`, const, static, type alias and macro definition, `push_symbol` records a symbol. The symbol has a qualified name, visibility, line span, a one-line signature, `///` doc lines and attribute names read from the nodes just above it.

When an attribute is a `cfg` that names `test` and has no `not(`, `is_cfg_test` says so and the symbol gets `CFG_TEST_ATTR` (`cfg(test)`) next to `cfg`. This covers `#[cfg(test)]` and `#[cfg(all(test, windows))]`. `#[cfg(not(test))]`, `#[cfg(windows)]` and `#[cfg(feature = "testing")]` do not get it. The dead-code check in [[Health Module]] reads this marker.

Inside a function body `walk_body` records calls, type mentions and names used as values. Items declared inside a body are extracted too, under the function's scope. `scan_tokens` handles macro arguments, which tree-sitter leaves as raw tokens: it rebuilds paths such as `a::b(...)` and `.name(...)`. `format_captures` adds names captured by format strings like `{name}`. `flatten_use` turns a `use` tree with braces into one `UseImport` for each name.

## Items

- `pub const CFG_TEST_ATTR: &str` — attribute recorded, beside `cfg`, on an item compiled only for tests (`#[cfg(test)]`, `#[cfg(all(test, windows))]`). The parser skips the bodies of `mod tests`, so such an item's uses there are never seen.
- `fn is_cfg_test(inner: &str) -> bool` — is the inside of an attribute (`cfg(all(test, windows))`) a `cfg` that names the word `test` and no `not(`? The same rule as the test scan's in `cl-wiki` (`rustscan::classify`).
- [[UseImport]] — one name brought into scope by a `use` declaration.
- `pub struct CallSite` — A call found in a function or method body.
- `pub struct ImplFact` — `impl Trait for Type` or an inherent `impl Type`.
- `pub struct ModDecl` — `mod name;` (file module) or `mod name { .. }` (inline).
- `pub struct TypeRef` — A type mentioned inside a symbol's declaration or body.
- `pub struct ValueRef` — A name used as a value, or called inside a macro's arguments.
- [[ParsedFile]] — struct
- `pub fn parse_rust(file: &str, module_path: &str, source: &str) -> Result<ParsedFile>` — parse one Rust source file. `module_path` is the qualified module the file defines, for example `cl_core::hash`.
- `fn format_captures(literal: &str) -> Vec<String>` — identifiers captured inline by a format string: `{name}`, `{name:>5}`.
- `fn quoted_paths(attribute: &str) -> Vec<Vec<String>>` — quoted strings in an attribute that look like paths: `"a::b"`.
- `fn split_path(text: &str) -> Vec<String>` — split `a::b::<T>::c` style text into plain segments.

And 2 more private items with no comment.

## Depends on

- [[Error]] — uses `external`, `invalid`
- [[Error Module]] — uses `Result`
- [[Symbol]] — uses `Symbol`
- [[SymbolKind]] — uses `SymbolKind`
- [[Visibility]] — uses `Visibility`
- [[ParsedFile]] — uses `ParsedFile`
- [[UseImport]] — uses `UseImport`

## Used by

- [[Sink]] — from `call`, `inherits`, `type_ref`, `value`
- [[Health Module]] — from `PASSIVE_ATTRS`, `is_test_symbol`
- [[Lang Module]] — from `link_imports`
- [[Scan Module]] — from `rust_file`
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

The ten inline tests parse a sample Rust file, and a few short sources, with `parse_rust`. They hold in place:

- Symbols: kind, visibility (public, `pub(crate)`, private, trait members public), doc text, one-line signature and attribute names for structs, enums, traits, methods, modules, functions and constants.
- The `cfg(test)` marker lands on `#[cfg(test)]` and `#[cfg(all(test, windows))]` items and on nothing else. `not(test)`, `windows` and a feature named `testing` stay unmarked.
- `use` trees are flattened with aliases, globs and `pub use`.
- Calls keep their path, method flag, owner and enclosing type, and their place in the source. Calls and value uses inside macro arguments, such as `format!`, are found, and a name after a dot is not a value.
- Impl facts, module declarations, type mentions, and the names a constant's value uses. An anonymous `const _` is no symbol; its uses go to the module.
- Broken source gives the good symbols and sets `has_errors`.

The `cl-wiki` tests reach this module through a scan of fixtures and check the generated wiki. The health tests lean on the extractor most: a constant read only by another constant or by a `const _` assertion, a method called inside `format!`, and a `#[cfg(test)]` constant read in `mod tests` must all count as used, and items local to a function body must be seen. The test map tests, including those in `crates/cl-wiki/tests/testmap/js_py.rs`, check that the map made from the scan equals the map made from the index. A failure there points at a wiki result, not at an extractor rule.

Left unprotected: a signature cut at its limit, doc text with attributes between lines, the skipping of `mod tests` bodies, odd macro token shapes, `#[serde(default = "...")]` path strings, and unions or macro definitions as symbols have no named check.

## Gotchas

- A value reference is recorded once for each owner and path. Locals are recorded too and just fail to resolve later.
- Calls are pushed in tree order, so `x.first().second()` is recorded as `second`, then `first`. Use the `at` byte offset to get source order.
- Items in a trait take the trait's visibility, since they carry no modifier. `pub(crate)` and any other restricted form become `Crate`.
- A signature is cut at 300 characters.
- Calls inside macro arguments are found by token pattern, not by parsing. Unusual macro syntax can be missed.
- The parser skips the bodies of `mod tests`. An item marked `CFG_TEST_ATTR` is seen as a symbol, but its uses inside those bodies are never seen.
- The `test` check is a text rule on the attribute: a word `test` with no identifier character beside it. The test scan in `cl-wiki` uses the same rule, so keep the two in step.

## See also

- [[_index]]
- [[cl-parse]]
