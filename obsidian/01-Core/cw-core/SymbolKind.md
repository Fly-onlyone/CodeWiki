---
tags: [core, cw-core]
---

# SymbolKind

> What kind of item a symbol is.

## What it does

`SymbolKind` names what sort of code item a symbol is: module, function, method, struct, enum, union, trait, impl, const, static, type alias, macro, class or interface. The parser sets it for every item it finds, and the index, the graph and the wiki read it. One enum serves all indexed languages: `Class` covers classes in Python, TypeScript, Java, C#, Kotlin and C++ (also Java and C# records and a Kotlin `object`), `Interface` covers interfaces in several languages, and C and C++ items map onto `Struct`, `Enum`, `Const`, `Static`, `Macro` and `Module` (a header).

## Source

- `crates/cw-core/src/model.rs` — definition of `SymbolKind`

## How it works

The kind is stored in the index as text. `as_str` gives the stored name, such as `type_alias`. `parse` turns stored text back into a kind; `symbol_from_row` in [[Store Module]] calls it when it rebuilds a [[Symbol]] from a database row. `is_type` is true for struct, enum, union, trait, class and interface. Code that decides which items earn their own concept note, such as the planner and the health check, uses it as the filter.

The serde form is snake_case, so JSON output and the stored text use the same names.

## Items

Declared as `pub enum SymbolKind`.

Members:

- `pub fn as_str(self) -> &'static str` — the snake_case name of the kind, as it is stored. `SymbolKind::parse` reads it back.
- `pub fn parse(s: &str) -> Option<Self>` — the kind of a name written by `SymbolKind::as_str`; `None` for any other text.
- `pub fn is_type(self) -> bool` — types are the symbols that can earn their own concept note.

## Used by

- [[cw-parse]] — from `c_callee`, `lookup_c`, `lookup_from`, `resolve_type_refs`
- [[Cfamily Module]] — from `fold_declared_elsewhere`, `list_defining_sources`, `type_index`
- [[Rust Module]] — from `push_symbol`, `simple_item`, `type_item`
- [[Scan Module]] — from `kind_of`, `merge_partial`
- [[Refactor Module]] — from `extract_types`, `split_files`
- [[Store Module]] — from `symbol_from_row`
- [[Go Module]] — from `symbol`
- [[Resolve Module]] — from `symbol`

## Tested by

3 tests inline in `crates/cw-core/src/model.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline/explained.rs`

```sh
cargo test -p cw-core --lib model::
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The unit test for enum text inside `crates/cw-core/src/model.rs` is the direct protection. It checks that `Module`, `TypeAlias`, `Macro`, `Class` and `Interface` read back through `parse` from `as_str`, and that class and interface count as types.

`crates/cw-wiki/tests/health.rs` uses kinds through whole runs on fixture repositories. Its fixtures hold traits, structs, methods, constants and functions, and expect each to be judged alive or dead by its kind: a private method of a type is no trait item, and a trait item called through `&dyn` is alive. `crates/cw-wiki/tests/pipeline/explained.rs` builds type notes from public structs and checks the limit of notes for one crate. If a parser set a wrong kind, these findings or notes would change, but the tests do not name the kind that failed.

Left unprotected: the round trip of the other kinds (function, method, struct, enum, union, trait, impl, const, static), `is_type` for them, and the rule that `parse` gives `None` for unknown text. A variant missing from `as_str` or `parse` may pass every test.

## Gotchas

- `parse` returns `Option` and gives `None` for an unknown name. The visibility and confidence enums fall back to a default instead. A caller must handle the `None`.
- Adding a variant needs three edits: the enum, `as_str` and `parse`. The round-trip test lists only some variants, so a missed arm may not fail a test.
- `Impl`, `Const`, `Static`, `Macro` and `Module` are not types by `is_type`, so they get no concept note of their own.
- A variant stands for more than its name in some languages. A C++ member is a `Method`, a C struct is a `Struct`, and a C or C++ enumerator is a `Const`. Check the variant's own comment before assuming a one-to-one map.

## See also

- [[_index]]
- [[Model Module]]
