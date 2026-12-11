---
tags: [core, cw-parse, module]
---

# Comp Module

> The components of the graph of glob targets, and the index of a barrel.

## Source

- `crates/cw-parse/src/resolve/comp.rs` — module `cw_parse::resolve::comp`

## Items

- `pub(super) struct Follows` — the segments that follow each prefix of the paths the resolver knows, and the paths whose text cannot be told from other paths (a colon at an end of a segment).
- `const GLOB_HOPS: usize` — A name is searched for this many globs away from a target at most: a search goes no deeper than `MAX_REEXPORT_DEPTH`.
- [[Comp]] — A strongly connected component of the graph of glob targets (a target leads to the targets its module globs).
- `pub(super) enum Closure` — what `Comp::closure` found.
- `pub(super) enum GlobIndex` — the glob targets of one module that can provide a name, by position in its list of globs (see `Resolver::glob_positions`).

## Depends on

- [[Resolve Module]] — uses `MAX_REEXPORT_DEPTH`
- [[Comp]] — uses `Comp`

## Used by

- [[Comp]] — from `closure`, `provides`, `walk`
- [[cw-parse]] — from `build_glob_index`, `follows`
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
- [[cw-parse]]
