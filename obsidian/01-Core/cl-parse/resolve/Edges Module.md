---
tags: [core, cl-parse, module]
---

# Edges Module

> Every edge of the repository: what each fact of a file points at.

## What it does

This module turns the facts parsed from each file (imports, modules, impls, calls, value uses, type uses) into the edges of the repository graph. Each edge says that one symbol or file imports, declares, implements, calls or references another, and how sure the resolver is. Uses of crates outside the repository are collected separately as external uses. The graph feeds blast radius, dependency paths and dead code reports.

## Source

- `crates/cl-parse/src/resolve/edges.rs` — module `cl_parse::resolve::edges`

## How it works

`Resolver::resolve` loops over every parsed file and runs six passes into a `Found` collector: `resolve_uses`, `resolve_mods`, `resolve_impls`, `resolve_calls`, `resolve_value_refs`, `resolve_type_refs`.

`Found::add` drops self edges and stores each edge once; for repeated calls it keeps the earliest position. An import that resolves is a file to file `Imports` edge. One that does not, and whose first segment is no local module, crate or toolchain crate, is recorded as an external use.

For calls, a method with a known self type matches with medium confidence. Otherwise it falls back to a bare name search, low confidence, and names common in the standard library are treated carefully. A plain path call must resolve to a function or method, with high confidence, or it is dropped. C family modules use `lookup_c`. Value refs become `Calls` or `References` by symbol kind. Finally the map is turned into `Edge` and `ExternalUse` values.

## Items

- `struct Found` — the edges and the outside uses found so far.
- `fn callable(k: SymbolKind) -> bool` — private function, returns `bool`; called by `Resolver::resolve_calls`, `Resolver::resolve_value_refs`.

## Depends on

- [[Model Module]] — uses `EdgeKind`
- [[Confidence]] — uses `Confidence`
- [[SymbolKind]] — uses `SymbolKind`

## Used by

- [[cl-parse]] — from `resolve_calls`, `resolve_impls`, `resolve_mods`, `resolve_type_refs`

## Tested by

No test reaches this code.

## Gotchas

- Only function and method targets count as callable (`callable`); a call that resolves to anything else is dropped.
- An unresolved path call is never guessed: it is assumed to be std, a dependency or a closure.
- Edges differ by confidence, so the same pair can appear twice with different confidence.
- External names are recorded differently for Rust, which joins the path tail, and other languages, which use the import's own text.
- No test reaches this file directly.

## See also

- [[_index]]
- [[cl-parse]]
