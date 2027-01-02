---
tags: [core, cl-graph, module]
---

# Graph Module

> Directed weighted graph over string-named nodes.

## What it does

This module holds the one data structure the graph crate works on: [[Graph]], a directed weighted graph whose nodes are named by strings. The names are symbol names or file paths. Everything else in the crate (ranking, cycles, communities, layout) reads a `Graph` or the number lists made from it.

## Source

- `crates/cl-graph/src/graph.rs` — module `cl_graph::graph`

## How it works

A graph is built with `from_weighted` or `from_edges`. The second one keeps only the edge kinds asked for and uses each edge's confidence as its weight, so a weakly resolved link counts less. The build step sorts and removes duplicate node names, then gives each name a number, so the numbering depends only on the names. Parallel edges add their weights and self loops are dropped. The graph keeps an outgoing list and an incoming list per node, both sorted. `undirected` makes a symmetric list for the community and layout code, adding the weights of both directions. `len`, `is_empty` and `edge_count` count nodes and edges (along the outgoing lists), and `id` turns a name into its number, or `None`.

## Items

- [[Graph]] — A directed weighted graph.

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

An inline test holds the construction rules. Node names come out sorted and without duplicates. Two edges between the same pair add their weights. A self loop is dropped. The outgoing and incoming lists agree, the edge count counts the merged edge once, and the symmetric view carries the summed weight.

The wiki test files build graphs by analysing small repositories, so they run this code on real edges. `crates/cl-wiki/tests/health.rs` has a case where a guessed edge of low confidence could close a loop, and expects only two real sibling files to be reported as a cycle. `crates/cl-wiki/tests/refactor.rs` expects one cycle-breaking suggestion for two files that use each other, naming the weaker link. `crates/cl-wiki/tests/pipeline.rs` generates a whole vault from a fixture.

`crates/cl-wiki/tests/pipeline/moves_and_gone.rs` runs the graph on every sync it makes. It moves types, renames crates and removes code, and checks which notes move, stay or go and that every link holds. It asserts nothing about a graph, a rank or a cycle. The other listed files (`agentdocs.rs`, `briefing.rs`, `decisions.rs` and `explanations/submit.rs`) also reach the graph only because they run an update first.

What they leave unprotected: `from_edges` is not tested on its own, so nothing checks that edge kinds are filtered or that a confidence turns into the expected weight. The `id` lookup, `is_empty`, and an edge naming a node that was not listed are not checked directly.

## Gotchas

- Node numbers are positions in the sorted name list. Adding a node can shift the numbers of others, so never store them between runs. Store names.
- Self loops are dropped without a warning, so a function that calls itself leaves no trace.
- An edge with a name not in `nodes` still creates that node.

## See also

- [[_index]]
- [[cl-graph]]
