---
tags: [core, cw-graph, module]
---

# Metrics Module

> Centrality and connectivity metrics.

## What it does

This module answers questions about the shape of the dependency [[Graph]]. Which nodes matter most (`pagerank`)? Which nodes sit on many routes between others (`betweenness`)? Which nodes form a cycle (`strongly_connected_components`)? What is the shortest chain from one node to another (`shortest_path`)? The analysis and the dependency-path query use the answers.

## Source

- `crates/cw-graph/src/metrics.rs` — module `cw_graph::metrics`

## How it works

`pagerank` repeats power iteration until the total change falls under a tolerance. An edge `a -> b` means a depends on b, so rank flows to what is depended on most. Rank held by nodes with no outgoing edges is spread evenly. Scores sum to 1. `strongly_connected_components` is Tarjan's algorithm with its own stack, not recursion, so a deep graph cannot overflow the call stack. A component with more than one node is a cycle. `betweenness` is Brandes' method on edge counts only, ignoring weights. `shortest_path` is a breadth-first search that counts edges and returns the node numbers from start to end, or `None`.

## Items

- `pub fn pagerank(g: &Graph, damping: f64, max_iterations: usize, tolerance: f64) -> Vec<f64>` — weighted PageRank by power iteration. Scores sum to 1. An edge `a -> b` means "a depends on b", so rank flows to the things most depended upon. Rank held by nodes with no outgoing edges is spread evenly.
- `pub fn strongly_connected_components(g: &Graph) -> Vec<usize>` — Tarjan's algorithm, iterative. Returns a component id per node; ids are numbered in order of each component's lowest node index.
- `pub fn betweenness(g: &Graph, max_pivots: usize) -> Vec<f64>` — Brandes betweenness centrality on the unweighted directed graph. Exact when the graph has at most `max_pivots` nodes. Larger graphs use `max_pivots` evenly spaced source nodes and scale the result, which keeps the cost bounded for 50K-node repositories.
- `pub fn shortest_path(g: &Graph, from: usize, to: usize) -> Option<Vec<usize>>` — shortest directed path from `from` to `to` by edge count, inclusive.

## Depends on

- [[Graph]] — uses `Graph`

## Used by

- [[Analyze Module]] — from `analyze`
- [[Query Module]] — from `dependency_path`
- [[Refactor Module]] — from `break_cycles`

## Tested by

4 tests inline in `crates/cw-graph/src/metrics.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/refactor.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-graph --lib metrics::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
cargo test -p cw-wiki --test refactor
```

## What the tests protect

The inline tests, one for each function, hold the main promises on tiny graphs.

- PageRank scores add up to 1, a node that many others depend on ranks above those that depend on it, and equal nodes get equal scores.
- Components group cycles: three nodes in a loop are one component, a second loop is another, and ids start at 0 for the lowest node.
- Betweenness peaks at the node every route passes through, and is zero elsewhere.
- The shortest path picks the route with fewer edges, and returns `None` when no route exists in that direction.

The wiki tests, mainly `crates/cw-wiki/tests/refactor.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/submit.rs` and `crates/cw-wiki/tests/pipeline.rs`, run these metrics as part of a whole analysis of small repositories, for example to break cycles and rank hotspots. They show that the analysis runs; they do not check metric values closely.

What they leave unprotected: the sampling used for graphs over `max_pivots` nodes, weights in PageRank, the damping and tolerance values, and an out-of-range node number in `shortest_path`. Deep graphs are not tried, so the claim that Tarjan runs without recursion is not checked by a test.

## Gotchas

- For a graph larger than `max_pivots` nodes, `betweenness` runs from evenly spaced start nodes and scales the result. It is an estimate, kept cheap for repositories of 50 thousand nodes.
- `betweenness` and `shortest_path` ignore edge weights; `pagerank` uses them.
- Component ids and results are plain numbers by node index, not names. Map them with `Graph::id` and `nodes`.
- `shortest_path` returns `None` for a node number out of range as well as for no route.

## See also

- [[_index]]
- [[cw-graph]]
