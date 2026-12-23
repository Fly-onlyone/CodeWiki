---
tags: [core, cl-core, module]
---

# Model Module

> Data model shared between the parser, index, graph and API layers.

## What it does

The plain data types of the code graph. The parser makes them, the index stores them, and the query, health and API layers read them. They are a file ([[Language]], `FileRecord`), a named thing in a file ([[Symbol]] with its `SymbolKind` and `Visibility`), and a relation between two nodes (`Edge` with its `EdgeKind` and [[Confidence]]). Nothing here does work. The module is the shared vocabulary.

## Source

- `crates/cl-core/src/model.rs` — module `cl_core::model`

## How it works

A graph node is the qualified name of a symbol, such as `cl_core::hash::sha256_hex`, or `file:<path>` for a file. `file_node` builds the second form.

Edge kinds are imports, calls, implements, references and declares. For a call, `site` holds the byte offset of the first such call in the caller's file; sorting a caller's edges by it restores source order. For other kinds it is 0.

Every enum has `as_str` and `parse` for the text stored in the index. They serialize with serde, in lower case or snake case.

`SymbolKind::is_type` marks structs, enums, unions, traits, classes and interfaces. Only those can earn their own concept note. `Visibility` has three levels: public, crate and private. Kinds that only some languages have (such as `Class`, `Interface` or the C and C++ uses of `Struct` and `Const`) are described on the variant.

## Items

- [[Language]] — source language of a file.
- `pub struct FileRecord` — one indexed source file. `path` is repo-relative with forward slashes.
- [[SymbolKind]] — what kind of item a symbol is.
- [[Visibility]] — who can reach a symbol.
- [[Symbol]] — A named code entity.
- `pub enum EdgeKind` — what a directed edge between two nodes means.
- [[Confidence]] — how sure the resolver is that an edge is real.
- `pub struct Edge` — A directed relation between two nodes. A node is a symbol's qualified name, or a repo-relative file path prefixed with `file:` for file-level nodes.
- `pub fn file_node(path: &str) -> String` — node id for a file-level node.

## Depends on

- [[Confidence]] — uses `Confidence`
- [[Language]] — uses `Language`

## Used by

- [[Scan Module]] — from `assert_same_edges`, `edge_of`, `file`, `scans_fixture_repository`
- [[Index]] — from `edges`, `edges_from`, `edges_to`, `files`
- [[Analyze Module]] — from `DEPENDENCY_KINDS`, `holds`, `of`
- [[Health Module]] — from `doc_drift`, `folders_of`, `of`
- [[Testmap Module]] — from `Indexed`, `RepoView`, `gather`
- [[Repo]] — from `Repo`, `build`, `calls_from`
- [[cl-parse]] — from `resolve`, `resolve_uses`
- [[Edges Module]] — from `Found`, `add`

## Tested by

3 tests inline in `crates/cl-core/src/model.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline/explained.rs`

```sh
cargo test -p cl-core --lib model::
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

Unit tests inside `crates/cl-core/src/model.rs` cover the vocabulary, and only a part of it. One checks language detection from a path: case-blind extensions, C and C++, Kotlin, and that a Gradle script is `Other`. Another checks the display names given to files without a parser, and the paths that must get none. A third checks that the text of `SymbolKind`, `EdgeKind` and `Confidence` reads back through `parse` (for a few variants each), that classes and interfaces count as types, and that `Confidence` is ordered.

End to end suites use these types through a whole run. `crates/cl-wiki/tests/health.rs` builds small repositories and checks dead code, drift and file health. Those checks lean on the model: a `Low` confidence edge must not make a file look like part of a cycle, and the visibility and attributes of an item decide whether it is a likely or only a possible dead one. `crates/cl-wiki/tests/pipeline/explained.rs` checks notes made from symbols, such as items listed in source order. They would fail if a field of `Symbol` or `Edge` changed meaning, but they check reports and notes, not the types.

Left unprotected: `Visibility` parsing, the default each `parse` falls back to, `file_node`, the call `site` offset order, and the serde defaults that let older stored data load.

## Gotchas

- `Language`, `Visibility` and `Confidence` parse unknown text to a default (`Other`, `Private`, `Low`). `SymbolKind` and `EdgeKind` return `None`, so [[Store Module]] must decide what a bad row means.
- `Symbol.attrs` and `Edge.site` carry `serde(default)`, so older stored data without them still loads.
- Line numbers are 1-based and inclusive.
- File paths use forward slashes and are relative to the repository root.

## See also

- [[_index]]
- [[cl-core]]
