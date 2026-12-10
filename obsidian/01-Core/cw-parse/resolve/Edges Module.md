---
tags: [core, cw-parse, module]
---

# Edges Module

> Every edge of the repository: what each fact of a file points at.

## Source

- `crates/cw-parse/src/resolve/edges.rs` — module `cw_parse::resolve::edges`

## How it works

1. `Resolver::resolve_calls` and `Resolver::resolve_value_refs` in [[cw-parse]] call `callable`.

## Items

- `struct Found` — the edges and the outside uses found so far.
- `fn callable(k: SymbolKind) -> bool` — private function, returns `bool`; called by `Resolver::resolve_calls`, `Resolver::resolve_value_refs`.

## Depends on

- [[Model Module]] — uses `EdgeKind`
- [[Confidence]] — uses `Confidence`
- [[SymbolKind]] — uses `SymbolKind`

## Used by

- [[cw-parse]] — from `resolve_calls`, `resolve_impls`, `resolve_mods`, `resolve_type_refs`

## Tested by

No test reaches this code.

## See also

- [[_index]]
- [[cw-parse]]
