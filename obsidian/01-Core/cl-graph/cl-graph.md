---
tags: [core, cl-graph]
---

# cl-graph

> Graph construction, metrics, community detection and layout for CodeLore.

## What it does

`cl-graph` is the graph math of CodeLore. It builds a directed weighted graph from the resolved edges of a repository, then measures it: importance, cycles, bridges, shortest routes, communities and a 2D layout for drawing. It depends only on `cl-core`, has no knowledge of files or databases and does no input or output, so it is small and easy to test. Every algorithm is deterministic: the same input gives the same output, so generated notes and stored layouts do not churn.

## Source

- `crates/cl-graph/Cargo.toml` — package manifest
- `crates/cl-graph/src/lib.rs` — crate root

## How it works

The crate root only re-exports. [[Graph Module]] defines the `Graph`. [[Metrics Module]] has `pagerank`, `strongly_connected_components`, `betweenness` and `shortest_path`. [[Community Module]] has `louvain`. [[Layout Module]] has `force_layout`. The metrics read the `Graph`. Community detection and layout read the symmetric number lists from `Graph::undirected`. Callers such as the analyze step, the query code and the refactor planner pull these pieces together.

## Items

Modules:

- [[Community Module]] — community detection.
- [[Graph Module]] — directed weighted graph over string-named nodes.
- [[Layout Module]] — Force-directed layout.
- [[Metrics Module]] — centrality and connectivity metrics.

## Tested by

10 tests inline in the crate's source files.

```sh
cargo test -p cl-graph
```

## What the tests protect

The crate's own tests are small checks on hand-made graphs, one group for each module. They hold the promises that the rest of CodeLore relies on: graph building is deterministic and merges edges, PageRank sums to 1 and favours what is depended on, cycles are found, betweenness finds a bridge, communities separate two linked groups, and the layout is repeatable and finite.

The wiki crate's tests then run these pieces on real small repositories, as part of building notes, reports and refactor plans.

The crate root `crates/cl-graph/src/lib.rs` only re-exports and has no test of its own.

What they leave unprotected: results on large graphs, weights, and the sampling used for big repositories. Nothing compares output against a known good answer for a repository-sized graph, so a change that keeps the small cases right but alters rankings at scale would pass.

## Gotchas

- Determinism is a rule here: names are sorted, ties go to the lowest index, and the layout uses its own random generator with a fixed seed. Do not add an algorithm that depends on hash order or the system clock.
- Results are numbers by node index. Keep the `Graph` around to turn them back into names.
- Large graphs trade exactness for cost in `betweenness`, which samples start nodes.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
