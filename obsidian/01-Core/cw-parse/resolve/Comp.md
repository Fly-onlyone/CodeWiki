---
tags: [core, cw-parse]
---

# Comp

> A strongly connected component of the graph of glob targets (a target leads to the targets its module globs).

## What it does

What a component provides is its own first segments and what the components it leads to provide, up to `GLOB_HOPS` away. A component with one link holds that link and no copy of its names, so a chain of targets costs a little for each; one with several links holds the union, which is then shared by every target that leads to it.

## Source

- `crates/cw-parse/src/resolve/comp.rs` — definition of `Comp`

## How it works

What the functions of this type call:

1. `provides` calls `names`.
2. `closure` calls `walk`, then `names`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[cw-parse]] — from `build_glob_index`, `finish_component`, `glob_positions`, `provided`
- [[Comp Module]] — from `GlobIndex`
- [[Resolver]] — from `Resolver`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/contracts.rs`, `crates/cw-wiki/tests/coverage.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/gitintel.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`
- and 8 more

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test contracts
cargo test -p cw-wiki --test coverage
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test gitintel
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[Comp Module]]
