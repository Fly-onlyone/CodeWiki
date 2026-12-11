---
tags: [core, cw-wiki, module]
---

# Integration Module

> The notes of the external packages the code uses and of the traits it follows as patterns.

## Source

- `crates/cw-wiki/src/render/integration.rs` — module `cw_wiki::render::integration`

## How it works

1. `RenderCtx::render_pattern` in [[cw-wiki]] calls `pattern_skeleton`. `pattern_skeleton` calls `Language::from_path` in [[Language]], then `kotlin_skeleton`, then `csharp_skeleton`, then `cpp_skeleton`. `kotlin_skeleton` calls `kotlin_type_parameters`, then `kotlin_override` (both in [[Render Module]]). `csharp_skeleton` calls `csharp_override` in [[Render Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `fn pattern_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> (&'static str, String)` — the code a new type writes to take on a trait pattern, and the language it is in.
- `fn kotlin_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for Kotlin: an interface is implemented, a class is extended through what it lets be overridden.
- `fn csharp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for C#: a class is extended through what it lets be overridden.
- `fn cpp_skeleton(symbol: &Symbol, methods: &[&&Symbol]) -> String` — the skeleton for C++: a class is extended through its virtual methods.

## Depends on

- [[Render Module]] — uses `cpp_override`, `csharp_override`, `kotlin_override`, `kotlin_type_parameters`
- [[cw-wiki]] — uses `MAX_LISTED`
- [[Language]] — uses `from_path`
- [[Symbol]] — uses `Symbol`

## Used by

- [[cw-wiki]] — from `render_pattern`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[cw-wiki]]
