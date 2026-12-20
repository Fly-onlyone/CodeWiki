---
tags: [core, cw-wiki, module]
---

# Render Module (render)

> The operations note, the index of each folder and the home note.

## What it does

This part of the renderer writes the notes that are about the wiki itself and not about one piece of code: the operations note (how to build and test), the map of contents (`_index`) of each folder, and the home note `_HOME`. The maps and the home note are what a reader opens first, so they link every other note with a one-line summary.

## Source

- `crates/cw-wiki/src/render/index.rs` — module `cw_wiki::render::index`

## How it works

`Dirs::new` runs once, when the render context is made. It walks every planned note a single time and fills three lookups: the notes of each folder, the map notes of the folders right below each folder, and a count of the notes (maps left out) in each folder and all folders under it. Before, every folder's map scanned all notes, which grew with folders times notes.

`render_index` takes the notes of one folder from `Dirs`, drops maps and the home note, sorts them by lowercase title and writes one bullet each with its summary. It then lists the child folders with their counts, and ends with links to `_HOME` and the parent map. A note with no link in the registry is skipped without a message.

`render_home` writes a tour sentence, then sections in a fixed order: architecture flows, the core folders of each crate or unit, integrations, patterns and operations (the first ten titles of each), and notes written by hand in folders no section reached (`hand_zone_section`). It keeps a list of reached folders so a hand-written folder is not listed twice. `reading_path` picks the first flow, the crate that most notes use, its highest-ranked type, and the build note.

`render_operations` writes the build and test commands found in the build files, plus a sentence for each CI workflow.

## Items

- `pub(super) struct Dirs<'a>` — the planned notes by folder, built once for the maps of every folder: a pass over every note for each folder grows with folders times notes.

## Depends on

- [[Plan Module]] — uses `Plan`, `Planned`

## Used by

- [[cw-wiki]] — from `render_index`, `summary_index`
- [[RenderCtx]] — from `RenderCtx`, `new`

## Tested by

1 test inline in `crates/cw-wiki/src/render/index.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --lib render::index::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline test checks that `Dirs` gives the same answers as a plain pass over all notes: the notes of a folder, its child maps and its count below, for every folder, the empty name and a missing folder. That keeps the speed-up honest.

The pipeline tests run `generate` on fixture repositories and check the result: the home note has its architecture section and links, a second run writes nothing, and every link resolves. The operations note is checked for its npm commands in the JavaScript case. The moves tests check that after a note moves to another folder, the folder maps and the home note still link every note (the link rate stays 1.0), and that the old folder's map is not left behind. The explained-note and suite tests meet the maps only as part of a full run.

Left unprotected: the role labels in the operations note, the order and the ten-title cut of the home zones, the hand-written zone section, and the choice of the reading path.

## Gotchas

- `below` counts the notes other than maps in a folder and in every folder under it, so a count in a map can look low by the maps.
- `Dirs` borrows from the `Plan`; build it from the final plan, or the maps miss notes.
- `render_home` still scans all notes once for each fixed zone: a handful of passes, not one for each folder.
- A note missing from the registry drops out of a map silently, not as an error.
- The home note's tour sentence changes with the repository: file-level mapping, no units, or crates versus packages.

## See also

- [[_index]]
- [[cw-wiki]]
