---
tags: [core, cl-graph, module]
---

# Layout Module

> Force-directed layout.

## What it does

This module gives every node a 2D position so the graph can be drawn. Linked nodes pull toward each other, all nodes push apart, and a mild pull to the centre keeps separate parts from drifting away. This is the ForceAtlas2 idea. The result is deterministic: the same graph and seed always give the same positions, so a stored layout does not jump between runs.

## Source

- `crates/cl-graph/src/layout.rs` — module `cl_graph::layout`

## How it works

`force_layout` starts with seeded random positions from `Rng`, a small SplitMix64 generator that gives the same numbers on every platform. A node's mass is its number of neighbours plus one. It then repeats for `iterations` rounds (120 by default):

1. Build a `QuadTree` of all positions. `repulsion` walks it and treats far groups of nodes as one lump, using the opening angle `theta`. This is the Barnes-Hut shortcut and avoids comparing every pair.
2. Add gravity toward the origin and a linear pull along each edge, scaled by its weight.
3. Compute swing (how much a force changed) and traction (how steady it is) and set a global speed from them. Speed may rise by at most half per round.
4. Move each node by its force times a per-node factor that shrinks when its force swings, and is capped so no step exceeds 10 units.

An empty graph returns nothing and a one-node graph returns the origin.

## Items

- `pub struct LayoutOptions` — public struct; used by `force_layout`.
- `struct Rng` — SplitMix64: small, fast, and identical on every platform.
- `pub fn force_layout(adjacency: &[Vec<(usize, f64)>], options: LayoutOptions) -> Vec<[f32; 2]>` — compute 2D positions for a symmetric weighted adjacency list.

And 3 more private items with no comment.

## Used by

- [[Analyze Module]] — from `analyze`

## Tested by

3 tests inline in `crates/cl-graph/src/layout.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`

```sh
cargo test -p cl-graph --lib layout::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests hold the promises a stored layout needs. The same graph and options give the same positions twice, every coordinate is finite, and another seed gives other positions. After enough rounds, linked nodes end nearer to each other than unlinked ones, on two triangles joined by one edge. An empty graph gives nothing, one node sits at the origin, and a large set of nodes with no edges still gives finite positions, which covers the case of points that coincide.

The wiki tests, such as `crates/cl-wiki/tests/pipeline.rs`, run the analysis, and with it the layout, on small repositories, so they show that it does not break a run. They check notes, not positions. `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/agentdocs.rs` and `crates/cl-wiki/tests/decisions.rs` have no check of it at all.

What they leave unprotected: exact coordinates, the Barnes-Hut shortcut against exact repulsion, and the effect of the options `scaling`, `gravity` and `theta`. Determinism is checked on one platform only; the generator is meant to be the same everywhere, but no test compares fixed values.

## Gotchas

- Only the seed makes it random. Change `seed`, `iterations`, `scaling`, `gravity` or `theta` and every stored position changes.
- Points on the same spot would split the tree forever, so the tree stops at depth 40 and keeps them in one cell.
- The input must be a symmetric adjacency list, as `Graph::undirected` gives.
- Positions are `f32`; the step limit and the speed floor of 1e-4 keep values finite.

## See also

- [[_index]]
- [[cl-graph]]
