---
tags: [core, cw-core]
---

# Symbol

> A named code entity.

## What it does

One named code entity found by the parser: a function, method, type, module, constant and so on. `qualified` is unique inside a repository, for example `cw_core::hash::sha256_hex`, and is the key every edge uses. Notes, health checks, the resolver and queries all start from a `Symbol`.

## Source

- `crates/cw-core/src/model.rs` — definition of `Symbol`

## How it works

A symbol records its short `name`, its [[SymbolKind]] and its [[Visibility]] (public, crate or private), the `file`, and a 1-based inclusive line range. `signature` is the declaration text up to the body with whitespace collapsed. `doc` is the leading documentation comment with markers removed. `parent` is the qualified name of the enclosing module, impl or trait, which gives the tree. `attrs` lists attribute names such as `derive`, `test` or `tokio::main`.

The [[Index]] stores symbols and returns them by name, file or qualified name. The [[Resolver]] looks symbols up to attach edges.

## Items

Declared as `pub struct Symbol`.

## Depends on

- [[SymbolKind]] — uses `SymbolKind`
- [[Visibility]] — uses `Visibility`

## Used by

- [[Health Module]] — from `dead_code`, `file_health`, `is_c_api`, `is_csharp_main`
- [[cw-parse]] — from `by_bare_name`, `c_bare_index`, `c_bare_name`, `c_callee`
- [[Explain Module]] — from `Callers`, `Step`, `Walk`, `callers_sentence`
- [[Cfamily Module]] — from `definitions_behind_an_umbrella_header_follow_a_few_includes_each`, `fold_declared_elsewhere`, `home_of`, `join_declarations`
- [[Discover Module]] — from `Ctx`, `Part`, `add_group`, `entries_of`
- [[Repo]] — from `Repo`, `build`, `children_of`, `is_go_test_package`
- [[Scan Module]] — from `merge_package`, `merge_partial`, `rust_file`, `scans_csharp_namespaces_symbols`
- [[Resolve Module]] — from `World`, `home_module`, `is_method`, `symbol`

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

No test builds a `Symbol` just to check the struct: the unit tests in `crates/cw-core/src/model.rs` cover language detection, the names of languages without a parser, and the text round trip of the enums, not this type.

The protection is indirect. `crates/cw-wiki/tests/health.rs` indexes small repositories and checks which symbols are reported dead. That only works when `qualified`, `kind`, `visibility`, `attrs` and `parent` are right: a `#[no_mangle]` item must be only a possible dead one, a private unused function a likely one, a private trait item reached through `&dyn` must be alive, and items local to a function must not show up. `crates/cw-wiki/tests/pipeline/explained.rs` checks that a module note lists its items in source order with their signature and comment, and that a long list stops and says how much it leaves out. A failing test there tells you the symbols were wrong or were read wrong, not which field.

Left unprotected: the 1-based and inclusive line range, whitespace collapsing of `signature`, and loading stored data that has no `attrs`.

## Gotchas

- Do not treat `name` as unique. Only `qualified` is.
- `attrs` matters for dead-code checks. An attribute macro can make an item reachable with no visible caller, so a symbol with attributes is only a possible dead one.
- `signature` and `doc` are text copies, taken when the file was parsed.
- `attrs` has `serde(default)`, so stored data without it still loads.

## See also

- [[_index]]
- [[Model Module]]
