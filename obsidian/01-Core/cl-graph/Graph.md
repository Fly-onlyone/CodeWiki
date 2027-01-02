---
tags: [core, cl-graph]
---

# Graph

> A directed weighted graph.

## What it does

`Graph` is the dependency graph of a repository in memory. Each node is a symbol or file; an edge `a -> b` means a depends on b. Each edge has a weight. The metrics in [[Metrics Module]], the cycle breaking in [[Refactor Module]] and the path search in [[Query Module]] all run on it.

## Source

- `crates/cl-graph/src/graph.rs` — definition of `Graph`

## How it works

`from_edges` filters the resolved edges by kind and gives each a weight from its confidence, then calls `from_weighted`. That sorts the node names, merges parallel edges by adding weights, drops self loops, and fills two lists per node: `out` (targets) and `inc` (sources). `id` finds a node number by name, `len` and `edge_count` count nodes and edges, and `undirected` makes the symmetric view for community and layout work.

## Items

Declared as `pub struct Graph`.

Members:

- `from_weighted` — build from weighted pairs. Parallel edges are merged by summing weights; self loops are dropped. Nodes are sorted by name for determinism.
- `from_edges` — build from resolved edges, keeping only `kinds` and weighting each edge by its confidence.
- `pub fn len(&self) -> usize` — the number of nodes.
- `pub fn is_empty(&self) -> bool` — true when the graph has no node.
- `pub fn edge_count(&self) -> usize` — the number of edges, counted along the outgoing lists.
- `pub fn id(&self, name: &str) -> Option<usize>` — the number of the node called `name`; `None` when there is no such node.
- `pub fn undirected(&self) -> Vec<Vec<(usize, f64)>>` — symmetric adjacency: weights of both directions summed per neighbor.

## Depends on

- [[Model Module]] — uses `Edge`, `EdgeKind`

## Used by

- [[Metrics Module]] — from `betweenness`, `pagerank`, `shortest_path`, `strongly_connected_components`
- [[Analyze Module]] — from `analyze`, `dependency_graph`
- [[Query Module]] — from `dependency_path`
- [[Refactor Module]] — from `break_cycles`

## Tested by

1 test inline in `crates/cl-graph/src/graph.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`, `crates/cl-wiki/tests/refactor.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/submit.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`

```sh
cargo test -p cl-graph --lib graph::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
cargo test -p cl-wiki --test refactor
```

## What the tests protect

A single inline test pins `from_weighted`: nodes sorted by name, parallel edges merged with summed weights, self loops dropped, `out` and `inc` agreeing, and `undirected` carrying the summed weight. Everything built on a `Graph` leans on those rules, so a failure there would show up as odd ranks or cycles elsewhere.

The wiki tests run the graph on small repositories. `crates/cl-wiki/tests/health.rs` expects two files that call each other to be reported as a cycle, and a guessed edge of low confidence not to make a third file part of one. `crates/cl-wiki/tests/refactor.rs` expects one cycle-breaking suggestion for two files that use each other. `crates/cl-wiki/tests/pipeline.rs` generates a whole vault from a fixture.

`crates/cl-wiki/tests/pipeline/moves_and_gone.rs` builds graphs each time it syncs, while types move between crates, packages are renamed and code is removed. Its checks are about where notes end up and whether their links hold. The files `agentdocs.rs`, `briefing.rs`, `decisions.rs` and `explanations/submit.rs` reach the graph the same way, as a side effect of an update. None of these tests looks at the graph's lists.

What they leave unprotected: `from_edges` (kind filter and confidence weight), `id`, `len` and `is_empty` have no test of their own, and no test builds a graph from a name that was not listed in `nodes`.

## Gotchas

- Node numbers come from sorted names, so they change when nodes are added.
- `out` and `inc` are public fields, but `index` is private; build graphs only through the constructors so the three stay in step.
- The graph owns no edge kinds. Which relations count is decided by the `kinds` argument at build time, so the same edges can give different graphs.

## See also

- [[_index]]
- [[Graph Module]]
