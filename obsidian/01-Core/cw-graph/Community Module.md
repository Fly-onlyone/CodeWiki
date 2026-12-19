---
tags: [core, cw-graph, module]
---

# Community Module

> Community detection.

## What it does

This module groups the nodes of the code graph into communities: sets of files or symbols that link to each other more than to the rest. CodeLore uses the groups to show which parts of a repository belong together. It uses the Louvain method, which picks groups that raise a score called modularity. Nodes are visited in index order and ties go to the lowest community id, so the same graph always gives the same groups.

## Source

- `crates/cw-graph/src/community.rs` — module `cw_graph::community`

## How it works

`louvain` takes a symmetric weighted adjacency list, as made by `Graph::undirected` in [[Graph]]. It repeats two steps.

1. `local_moving` starts with each node alone. It sweeps the nodes in order and moves each one to the neighbouring community with the best modularity gain, until a sweep moves nothing or 100 sweeps are done.
2. If something moved, `renumber` gives the communities ids from 0, and the graph is collapsed to one node per community. Weight inside a community becomes a self loop, so node strength stays the same at the next level.

It stops when nothing moves or one community is left. The final ids come from `renumber`, so they count up in order of each community's lowest node. [[Analyze Module]] calls it.

## Items

- `const MAX_SWEEPS: usize` — upper bound on local-moving sweeps per level; real graphs settle far sooner.
- `pub fn louvain(adjacency: &[Vec<(usize, f64)>]) -> Vec<usize>` — partition a symmetric weighted adjacency list. Returns a community id per node, numbered in order of each community's lowest node index.
- `fn local_moving(adj: &[Vec<(usize, f64)>]) -> (Vec<usize>, bool)` — one level of greedy modularity optimization.
- `fn renumber(ids: &[usize]) -> (Vec<usize>, usize)` — map arbitrary ids to `0..count` in order of first appearance.

## Used by

- [[Analyze Module]] — from `analyze`

## Tested by

2 tests inline in `crates/cw-graph/src/community.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-graph --lib community::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline tests hold the plain promises. Two groups of fully linked nodes joined by one bridge come out as two communities, numbered from 0 in order of their lowest node. Isolated nodes stay alone, and an empty graph gives an empty answer.

The wiki test files `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/health.rs`, `crates/cw-wiki/tests/agentdocs.rs` and `crates/cw-wiki/tests/decisions.rs` run an update or the whole analysis on small repositories, and communities are only one part of what that builds. `pipeline.rs` generates the vault of a fixture and checks its notes; the other three check dead code and drift, the briefing in `CLAUDE.md`, and decision records. None of them looks at a community. They show that the step runs without failing on real graphs, not that the groups are good.

What they leave unprotected: the second level of the method (collapsing communities and moving again), the sweep cap, weighted edges, and the tie rule. The inline cases are small enough that one level settles them. A change that breaks the collapse step would pass.

## Gotchas

- The input must be symmetric. A directed list gives wrong gains.
- A move must beat the best gain by more than 1e-12, so tiny float differences cannot cause flipping.
- A graph with no weight at all returns every node alone.
- Isolated nodes stay in their own community.
- `MAX_SWEEPS` is a safety cap; real graphs stop long before it.

## See also

- [[_index]]
- [[cw-graph]]
