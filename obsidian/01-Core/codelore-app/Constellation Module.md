---
tags: [core, codelore-app, module]
---

# Constellation Module

> The constellation behind the glass: a made-up graph of notes and the links between them, which the backdrop (`backdrop.rs`) draws over its soft color.

## What it does

This module makes up the sky that [[Backdrop Module]] draws over its soft color: a graph of notes and the links between them. It says what the app is about. The notes are not real ones. A fixed seed lays them out, so every start and every repository shows the same sky, and nothing is asked of the backend.

The nodes form three clusters, one for each of the theme's brand colors. Inside a cluster the links form a tree around a hub, plus a few links that close loops. One bridge joins each pair of clusters, so the whole sky is one graph.

Light travels along the links as pulses. A pulse runs a link and may go on from the node it reaches. Pulses come now and then by themselves, and often while a wiki is being written.

The module also answers the questions that drawing needs: where a node is in its slow drift, how bright a pulse is, and how strongly the pointer lights a node or a link. It paints nothing and uses no UI types.

## Source

- `crates/codelore-app/src/constellation.rs` — module `codelore_app::constellation`

## How it works

`Constellation::new` calls `from_seed` with a fixed `SEED`. A `Rng` (SplitMix64) gives the numbers.

1. Layout: a grid of 7 by 6 nodes. Each node moves off its cell's middle by up to 38 percent of the cell. Each takes one of three clusters, whose centres sit in set places of the window.
2. Links: inside a cluster the nodes form a tree around a hub. About 30 percent of nodes get one more link, to their second nearest neighbour, which closes a loop. `add_link` skips a link between a node and itself and a link that exists. One bridge joins each pair of clusters where they come closest. `distance` measures as on a window 1.6 times wider than tall.
3. Drift: `Node::place` gives where a node is at a phase of the drift, a small wander of 1.2 percent of the window's shorter side.
4. Light: `Traffic` holds the pulses. `advance` is called each frame with the clock and a `busy` flag. A pulse runs a link, then may go on along another link from the node it reaches, until its hops are used up. Quiet, a pulse starts every 3.5 seconds on average, with at most 4 at once and 3 hops. Busy (a wiki is being written), every 0.35 seconds, at most 18 at once and 6 hops.
5. Drawing support: `Pulse::brightness` and `Pulse::flash` give the glow along a link and at its end node. `segment_distance` and `lit` give the pointer's light on links and nodes.

The shell in [[Backdrop Module]] builds the sky and the traffic, and draws them.

## Items

- `const COLUMNS: usize` — nodes in the constellation: a grid of `COLUMNS` by `ROWS`, each moved off its cell's middle.
- `pub const NODES: usize` — public constant; used by `Constellation::from_seed`.
- `pub const CLUSTERS: usize` — clusters, one per brand color.
- `const CENTRES: [(f32, f32); CLUSTERS]` — where each cluster gathers, as shares of the window's width and height: one behind the sidebar and the left margin, one up and right, one low and right, so that each color shows beside the page.
- `const ASPECT: f32` — width over height of the window the distances are measured for, so that "nearest" looks nearest on a wide window.
- `const SEED: u64` — the seed the sky is laid out from. Any value makes a sky; this one was looked at.
- `const REACH: f32` — how far a node wanders from its place, as a share of the window's shorter side.
- `struct Rng` — A small, fast generator of numbers that look random: SplitMix64. The sky and the pulses need nothing better, and no crate is brought in for it.
- `pub struct Node` — one note of the sky.
- `pub struct Constellation` — the whole sky: its nodes and the links between them.
- `fn distance(a: (f32, f32), b: (f32, f32)) -> f32` — distance between two resting places, measured as on a wide window.
- `fn add_link(links: &mut Vec<[usize; 2]>, a: usize, b: usize)` — link `a` and `b`, unless they are one node or linked already.
- `pub struct Pulse` — light running along one link.
- `const FLASH_FROM: f32` — how far along its link a pulse is when the node ahead starts to flash.
- `const SPEED: f32` — speed of a pulse, in the units of `distance` per second.
- `const RUN: (f32, f32)` — the shortest and longest a pulse takes for one link, in seconds.
- `fn run_time(length: f32) -> f32` — seconds a pulse takes to run a link `length` long.
- `pub struct Traffic` — the pulses on their way, and when the next one sets out.
- `pub fn segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32` — how far `p` is from the nearest point of the segment from `a` to `b`.
- `pub fn lit(distance: f32, radius: f32) -> f32` — how strongly something at `distance` pixels from the pointer is lit, from 1 under the pointer to 0 at `radius` and beyond, easing out at the rim.

And 9 more items.

## Used by

- [[Backdrop Module]] — from `Shell`, `drift`, `new`, `sky`

## Tested by

16 tests inline in `crates/codelore-app/src/constellation.rs`.

- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app constellation::
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

The tests are in the module itself and need no window.

- The sky: `the_sky_is_the_same_every_time`, `every_node_rests_inside_the_window`, `every_cluster_has_nodes_enough_to_read_as_a_graph`, `links_are_real_and_unique_and_every_node_has_one`, `the_whole_sky_is_one_graph` and `hubs_stand_out`.
- The drift: `a_node_closes_its_loop_and_stays_within_reach`.
- The numbers: `the_generator_stays_in_its_range`.
- One pulse: `a_pulse_runs_from_nothing_to_its_node` covers progress, brightness and the flash. `a_pulse_takes_a_while_on_any_link` holds the run time between its limits. `a_pulse_goes_on_from_the_node_it_reached` checks that it takes another link and ends when its hops are used up.
- Traffic: `pulses_come_now_and_then_and_often_while_busy`, `no_more_pulses_run_than_the_cap` and `writing_starts_pulses_at_once`.
- The pointer: `a_segment_is_as_far_as_its_nearest_point` and `the_pointer_lights_what_is_near_it`.

Nothing here tests how the sky is painted; that is in [[Backdrop Module]].

## Gotchas

- The sky never changes, and nothing is asked of the backend. Changing `SEED` or the grid redraws every user's sky.
- Positions are shares of the window, so the layout stretches with it. `ASPECT` sets how distances are measured: which nodes count as nearest, and so the clusters and links, and how long a pulse takes on a link.
- A pulse takes between 0.7 and 2.6 seconds for a link, whatever its length (`run_time` clamps it).
- The module has no UI types, so tests check it without a window: the sky is the same each time, every node has a link, and the whole sky is one graph.
- The nodes stay put when the backdrop stands still. The motion setting, an inactive window and software drawing all stop the drift and pulses in [[Backdrop Module]], not here.

## See also

- [[_index]]
- [[codelore-app]]
