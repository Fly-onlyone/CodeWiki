---
tags: [core, cl-parse]
---

# Comp

> A strongly connected component of the graph of glob targets (a target leads to the targets its module globs).

## What it does

A `Comp` stands for a set of glob targets that can all reach each other, plus the targets they lead to. It answers one question for the resolver: may a glob import provide a name that starts with this segment? It stores each name set once and shares it, so large barrels of globs stay cheap in memory.

## Source

- `crates/cl-parse/src/resolve/comp.rs` — definition of `Comp`

## How it works

A component has `own` names, an `open` flag, `links` to other components, and optionally `all`, the union of everything within `GLOB_HOPS`. With one link it stores no copy of names. With several links it stores `all` and the walk stops there.

`provides` checks `open` and the names, then follows the first link, one line of components. `walk` visits breadth-first, nearest first, with a seen set so cycles end, until the visitor returns true. `closure` uses `walk` to collect names. It returns `Closure::Open` when it meets an open component, or `Closure::TooMany` when the set grows past `room`. Otherwise it returns `Closure::Names`. `names` returns `all` when present, else `own`.

## Items

Declared as `pub(super) struct Comp`.

Members:

- `fn drop(&mut self)` — A long chain of components is dropped one by one, not by recursion.
- `pub(super) fn names(&self) -> &HashSet<String>` — internal method, returns `&HashSet<String>`; called by `Comp::closure`, `Comp::provides`.
- `pub(super) fn walk(&self, mut visit: impl FnMut(&Comp) -> bool) -> bool` — visit this component and those it leads to, nearest first, until `visit` says stop; whether it did.
- `pub(super) fn provides(&self, first: &str) -> bool` — whether the component may provide a name that starts with `first`. A recorded component leads to one component at most unless it holds the union, so this follows a single line of links.
- `pub(super) fn closure(&self, room: usize) -> Closure` — everything the component provides, when that is at most `room` names.

## Depends on

- [[Comp Module]] — uses `Closure`, `GLOB_HOPS`

## Used by

- [[cl-parse]] — from `build_glob_index`, `finish_component`, `glob_positions`, `provided`
- [[Comp Module]] — from `GlobIndex`
- [[Resolver]] — from `Resolver`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/contracts.rs`, `crates/cl-wiki/tests/coverage.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/gitintel.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`
- and 10 more

```sh
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test contracts
cargo test -p cl-wiki --test coverage
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test gitintel
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

No test calls `Comp` directly, but the tests in `crates/cl-parse/src/resolve/tests.rs` reach it through the resolver. They build barrels, chains, diamonds, cycles (also in the middle of a chain) and opaque namespaces, and require that the indexed lookup gives the same answers as a visit of every glob target. That holds `provides` and `closure` to their promise: the answer never differs from the full search. They also hold the depth limit (a chain of single globs resolves to depth six and no further), the fallback when a union has no room for its names (`TooMany` and open, where an open target is visited and nothing is stored), and the cost rules: a chain costs a little for each link and a shared target is stored once.

Two tests in `crates/cl-parse/src/resolve/tests/growth.rs` count the glob targets tried: for names imported from the top of a Python package, and for C# names used from a test namespace. Both require a few for each name. The other growth tests there are about C includes and bare names and do not reach `Comp`.

The listed `cl-wiki` tests run the whole indexer on small fixtures with no barrels of this kind, so they only run the resolver past this code.

Unprotected: no test builds a chain long enough to show that the hand-written `Drop` avoids a stack overflow, and the debug-only assertion that a component without `all` has at most one link has no check.

## Gotchas

- `provides` assumes a component without `all` has at most one link. It only asserts this in debug builds, and in release it follows the first link only.
- `walk` does not go past a component that holds `all`, since that already holds the union.
- `Drop` is written by hand to avoid deep recursion on long chains. Keep that when changing the fields.

## See also

- [[_index]]
- [[Comp Module]]
