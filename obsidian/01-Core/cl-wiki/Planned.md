---
tags: [core, cl-wiki]
---

# Planned

> `Planned` is one note that the wiki should have, decided before any text is written.

## What it does

`Planned` is one note that the wiki should have, decided before any text is written. It says what the note is about, what kind it is, where in the vault (the wiki folder) it belongs, what it is called and which source files it describes. The planner makes the list, and the later steps of a wiki run name, render and save each entry.

## Source

- `crates/cl-wiki/src/plan.rs` — definition of `Planned`

## How it works

The `plan` function runs one stage for each sort of note, and each stage pushes `Planned` values onto one list. Map notes (`_index`) come after the content notes, because their folders are taken from the `dir` of the others. The home note is last.

The fields have separate jobs:

- `id` is the stable identity, such as `crate:`, `mod:` or `type:` followed by a name. A run uses it to find the note it saved before.
- `subject` is what the renderer should write about. It carries the data that needs, for example the calls of a startup flow.
- `dir` and `title` propose where a new note goes. `planned_path` joins them into a vault path, with fixed file names for the home and map notes.
- `sources` are the files the note describes, the main one first.

Later steps do not take the proposal as final. `freeze_names` lets a planned note take over a matching note that a person wrote. `reserve_paths` keeps the path of a note that already exists, and reserves a free name for a new one. It then sets `title` to the file name, so the heading matches links.

## Items

Declared as `pub struct Planned`.

## Depends on

- [[Plan Module]] — uses `Subject`
- [[NoteKind]] — uses `NoteKind`

## Used by

- [[cl-wiki]] — from `input_of`, `reading_path`, `render_crate`, `render_crate_flow`
- [[Stages Module]] — from `build_note`, `crate_flow_note`, `file_notes`, `home_note`
- [[Moves Module]] — from `End`, `Namesakes`, `carry_moves`, `end_of`
- [[Sync Module]] — from `carry`, `describe_packages`, `freeze_names`, `hand_zones`
- [[Plan Module]] — from `Plan`, `plan`
- [[Render Module (render)]] — from `Dirs`, `in_dir`
- [[Generate Module]] — from `NoteInput`
- [[Adopt Module]] — from `planned_path`

## Tested by

2 tests inline in `crates/cl-wiki/src/plan.rs`.

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --lib plan::
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The tests check `Planned` through the notes a full run writes, not as a value.

They hold in place that a second run over unchanged code writes nothing. A note keeps its id while its subject stays, and takes a new one when the subject's name changes. Notes that would share a name are told apart. A moved, renamed or split subject keeps what an agent wrote when the match is clear, and carries nothing when two new notes could be the old one. An explained note keeps its place when a ranking limit would drop it. A note written by hand is taken over without changing its text.

They also check the folder, title and main source of selected notes in several languages.

Left unprotected: the tags are checked for only a few notes. I found no check of the limit on the source files of an integration or suite note, or of the fallback that picks source files for a package without a root module.

## Gotchas

- `title` is only a wish until names are reserved. An existing note keeps its old path, whatever `dir` and `title` say now.
- The order of the list matters. Names are reserved in that order, so a new stage placed early can change the names that later notes get.
- The order of `sources` matters. The first file is used to recognise a subject whose id changed.
- `sources` is empty for the home and map notes.
- The prefix of an `id` is relied on elsewhere. Pins (ids of explained notes, which keep their place) are read by prefix, and `owners` builds `crate:`, `mod:` and `type:` ids again to find which note documents a symbol. A changed format must be changed in all these places.
- An `id` names the place of its subject. Moved code gets a new one, and a separate step has to carry the old note over.

## See also

- [[_index]]
- [[Plan Module]]
