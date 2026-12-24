---
tags: [core, cl-wiki, module]
---

# Analyze Module

> Graph metrics for a scanned repository.

## What it does

After a repository is scanned, this module turns the symbol edges into numbers per symbol: how central it is, whether it sits in a loop, which cluster it belongs to, and where to draw it. Those numbers feed health scores, dead-code checks, refactoring hints and the graph view in the app.

It also decides which edges are strong enough for a note to name. A call matched by nothing but an equal method name is often wrong.

## Source

- `crates/cl-wiki/src/analyze.rs` — module `cl_wiki::analyze`

## How it works

`dependency_graph` builds a directed graph whose nodes are every symbol's qualified name. Only edges of kind Calls, References and Implements count as dependencies (`DEPENDENCY_KINDS`).

`analyze` then runs these steps on that graph:

- `pagerank` with damping 0.85, up to 100 rounds.
- `betweenness`, sampled from 256 source nodes.
- `strongly_connected_components`, to find dependency loops.
- `louvain` community detection on the undirected copy.
- `force_layout` on the undirected copy, giving x and y.

Each result array is indexed by node position. The function zips them into one `NodeMetrics` per node and returns the list. `metrics_map` turns that list into a lookup by name.

`Joined` is separate from the metrics. The renderer uses it to fill the `Depends on` and `Used by` lists of notes. `Joined::of` records every pair of files that has an edge surer than low confidence. `holds` then accepts an edge when it is surer than low. It accepts a low edge only when both ends are in one place, when the caller is C or C++, when the two places already have a surer edge, or when both ends are methods of one type. For Go, the place is the package folder, not the file.

## Items

- `pub const DEPENDENCY_KINDS: [EdgeKind; 3]` — edge kinds that express "depends on" between symbols.
- `pub(crate) struct Joined<'a>` — which edges are more than an equal method name. A call on a receiver of unknown type is matched to the method of its name (`Confidence::Low`). In a large repository half of those matches are wrong when nothing else joins the two places: `flag.load(..)` of an `AtomicBool` is not the `load` of a store. A note must not name such a user, so it takes a match only when the caller's file has a surer edge to the file of the method (it imports, names or calls something there), or when both are methods of one type, whose `impl` blocks are in two files.
- `const BETWEENNESS_PIVOTS: usize` — sources sampled for betweenness on large graphs.
- `pub fn dependency_graph(facts: &RepoFacts) -> Graph` — build the symbol dependency graph.
- `pub fn analyze(facts: &RepoFacts) -> Vec<(String, NodeMetrics)>` — compute every per-node metric and a layout, sorted by node name.
- `pub fn metrics_map(metrics: &[(String, NodeMetrics)]) -> HashMap<&str, &NodeMetrics>` — public function, returns `HashMap<&str, &NodeMetrics>`.

## Depends on

- [[Metrics Module]] — uses `betweenness`, `pagerank`, `strongly_connected_components`
- [[Graph]] — uses `Graph`, `from_edges`, `undirected`
- [[Model Module]] — uses `Edge`, `EdgeKind`
- [[Layout Module]] — uses `default`, `force_layout`
- [[Language]] — uses `from_path`, `is_c_family`
- [[Community Module]] — uses `louvain`
- [[Store Module]] — uses `NodeMetrics`
- [[Symbol]] — uses `Symbol`

## Used by

- [[Health Module]] — from `dead_code`, `of`
- [[Query Module]] — from `dependency_path`, `related`
- [[Query Module (api)]] — from `graph`
- [[Refactor Module]] — from `load`
- [[Service Module]] — from `reindex`
- [[RenderCtx]] — from `new`

## Tested by

1 test inline in `crates/cl-wiki/src/analyze.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`

```sh
cargo test -p cl-wiki --lib analyze::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline test covers `Joined`. It holds that an equal method name alone does not join two places. It does join them when the caller's file imports something there, when both methods belong to one type in one crate, in one file, within a Go package, and for C++. A namesake type in another crate is another type. An edge of medium confidence always holds.

No test asserts a metric value, and no test calls `analyze` by name. The test files listed reach it through a sync or a generate call: they scan a fixture repository, compute the metrics, and check the notes, health findings or briefings that come out. So they protect one thing in practice: `analyze` runs on small repositories without a panic and returns metrics the generator can use. The health tests check dead code, file cycles and file scores, but those read the index edges and the file graph, not these metrics.

Unprotected: which edge kinds count as dependencies, the PageRank damping, the sampling of betweenness, the grouping into communities, the layout positions, the sorting of the result by name and the finding of loops. A change to any of these would pass every test unless it changed a visible note.

## Gotchas

- Betweenness is sampled (256 pivots), so on large graphs it is an estimate, not exact.
- Community and layout use the undirected graph. Pagerank, betweenness and loops use the directed one.
- Symbols with no dependency edges are still nodes, so they get metrics and a layout position.
- `analyze` uses every dependency edge, the low ones too. The `Joined` filter applies only to what notes name, so the metrics and the lists in a note can disagree.

## See also

- [[_index]]
- [[cl-wiki]]
