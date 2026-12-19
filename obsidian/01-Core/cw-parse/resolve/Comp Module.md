---
tags: [core, cw-parse, module]
---

# Comp Module

> The components of the graph of glob targets, and the index of a barrel.

## What it does

When a module does `use other::*`, the resolver must know which names that glob can supply without opening every target again for each lookup. This module holds the data types for that: `Comp`, a group of mutually reachable glob targets with the names they provide, `Closure`, the answer of a full search, and `GlobIndex`, the per-module lookup table for globs. It keeps a lookup cheap even for a barrel module with many globs.

## Source

- `crates/cw-parse/src/resolve/comp.rs` — module `cw_parse::resolve::comp`

## How it works

`Comp` nodes form a graph. Each holds its own first segments, a flag `open` for any name, and links to the components it leads to. `Comp::provides` follows a single chain of links and answers whether a first segment may be provided. `Comp::closure` walks the graph with `Comp::walk`, collects names, and stops early. It gives `Closure::Names`, `Closure::Open` or `Closure::TooMany` when the names pass the room given.

`GlobIndex` has two shapes. `Few` keeps the component of each target in order. `Many` is for a barrel: `by_name` maps a first segment to the groups that can provide it, `groups` lists target positions with the same component, and `open` lists the targets that may provide anything. `Follows` carries the next segments after each path prefix, and the paths it cannot tell apart.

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
- and 9 more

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

## What the tests protect

This file has no tests of its own. The tests of the glob index sit in `crates/cw-parse/src/resolve/tests.rs`, and they reach `Comp` and `GlobIndex` through the resolver. They build worlds of barrels, chains of barrels, diamonds, cycles (also in the middle of a chain), aliases, folder modules and opaque Go, Kotlin and C# namespaces. Each time they compare the indexed lookup with a mode that visits every glob target, and the answers must be the same. They also hold the depth limit (a chain of single globs resolves to depth six and no further), a segment with a colon, one ambiguous path that leaves an unrelated barrel indexed, the case with no room for names (the `TooMany` and open fallbacks, where a barrel tests each target and nothing is stored), and the cost: a target that many modules glob is stored once, and a chain of globs costs a little for each link.

A test in `crates/cw-parse/src/resolve/tests/growth.rs` builds a Python package whose `__init__` globs its own subpackages, and requires that a name imported from the top tries only a few glob targets. The other growth tests there are about C includes and bare names, and do not reach this file.

One test, `the_indexed_scan_of_this_repository_matches_the_full_one`, scans the repository's own `crates` folder and compares the indexed edges with the full ones. It is ignored by default; run it with `--ignored`.

The listed `cw-wiki` tests scan small fixtures end to end and check the wiki. They use no glob barrels of this kind, so they only run the resolver past this code.

Unprotected: no test builds a very long chain to prove that the custom `Drop` of `Comp` avoids a stack overflow, and `Comp::provides` and `Comp::closure` are checked only through full lookups.

## Gotchas

- The search depth is `GLOB_HOPS`, equal to `MAX_REEXPORT_DEPTH`. A name further away is not found.
- `Comp` has a custom `Drop` so a long chain is freed in a loop, not by recursion that could overflow the stack.
- `Follows::ambiguous` exists because a colon at the end of a segment makes some path texts impossible to tell apart.

## See also

- [[_index]]
- [[cw-parse]]
