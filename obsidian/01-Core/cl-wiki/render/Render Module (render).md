---
tags: [core, cl-wiki, module]
---

# Render Module (render)

> The operations note, the index of each folder and the home note.

## What it does

This part of the renderer writes the notes that are about the wiki itself and not about one piece of code: the operations note (how to build and test), the map of contents (`_index`) of each folder, and the home note `_HOME`. The maps and the home note are what a reader opens first, so they link every other note with a one-line summary.

## Source

- `crates/cl-wiki/src/render/index.rs` — module `cl_wiki::render::index`

## How it works

`Dirs::new` runs once, when the render context is made. It walks every planned note a single time and fills three lookups: the notes of each folder, the map notes of the folders right below each folder, and a count of the notes (maps left out) in each folder and all folders under it. A pass over all notes for every folder would grow with folders times notes.

`render_index` takes the notes of one folder from `Dirs`, drops maps and the home note, sorts them by lowercase title and writes one bullet each with its summary. It then lists the child folders with their counts, and ends with links to `_HOME` and the parent map. A note with no link in the registry is skipped without a message.

`render_home` writes a tour sentence, then sections in a fixed order: architecture flows, the core folder of each unit, integrations, patterns and operations (the first ten titles of each), and notes written by hand in folders no section reached (`hand_zone_section`). It keeps a list of reached folders so a hand-written folder is not listed twice. `reading_path` picks the first flow, the unit that most notes use, its highest-ranked type, and the build note.

`render_operations` writes the sources with the role of each file, the build and test commands of the build files, one sentence that names the CI workflows, the units that build a program, and a link to the dependency flow.

## Items

- `pub(super) struct Dirs<'a>` — the planned notes by folder, built once for the maps of every folder: a pass over every note for each folder grows with folders times notes.

## Depends on

- [[Plan Module]] — uses `Plan`
- [[Planned]] — uses `Planned`

## Used by

- [[RenderCtx]] — from `RenderCtx`, `new`
- [[cl-wiki]] — from `render_index`

## Tested by

1 test inline in `crates/cl-wiki/src/render/index.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib render::index::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline test checks that `Dirs` gives the same answers as a plain pass over all notes, for every folder, the empty name and a missing folder. That keeps the speed-up honest.

The pipeline tests run `generate` on fixture repositories and check the result. They hold the whole text of the operations note, with the role of each build file, the order of the commands and the sentence about CI, because other tools read it. They hold the commands for npm, pnpm, yarn and bun projects, and that the operations note names the Python test runner that can run the tests. The home note has its architecture section, the summary sentence for each language and a link to each core folder, and a second run writes nothing. A repository without code gets a home note that names no crates. A folder of hand-written notes with its own map is linked, one without lists its notes, and no folder is listed twice. A folder map lists the suite notes of its unit, and every link still resolves after notes move.

Left unprotected: the order and the ten-title cut of the home zones, the cap on hand-written note names, and the choice of the reading path.

## Gotchas

- `below` counts the notes other than maps in a folder and in every folder under it, so a count in a map can look low by the maps.
- `Dirs` borrows from the `Plan`; build it from the final plan, or the maps miss notes.
- `render_home` still scans all notes once for each fixed zone: a handful of passes, not one for each folder.
- A note missing from the registry drops out of a map silently, not as an error.
- The home note's tour sentence changes with the repository: file-level mapping, no units, or crates versus packages.

## See also

- [[_index]]
- [[cl-wiki]]
