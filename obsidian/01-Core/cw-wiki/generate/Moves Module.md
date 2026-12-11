---
tags: [core, cw-wiki, module]
---

# Moves Module

> Notes that follow their subject to another place in the code.

## Source

- `crates/cw-wiki/src/generate/moves.rs` — module `cw_wiki::generate::moves`

## How it works

1. `Run::carry` in [[Sync Module]] calls `follow_units`. `follow_units` calls `unit_subfolder`, then `read_optional` in [[Adopt Module]], then `body_hash` in [[Manifest Module]], then `file_for` in [[cw-illustrate]].
2. `Run::carry` in [[Sync Module]] calls `carry_moves`. `carry_moves` calls `movable`, then `file_stem_lower`, then `planned_path`, then `read_optional` (both in [[Adopt Module]]), then `body_hash` in [[Manifest Module]], then `file_for` in [[cw-illustrate]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `fn unit_subfolder(path: &str) -> Option<&str>` — the folder a vault path is in, when it is below a unit of `01-Core`.
- `follow_units` — A unit that changes its name or its folder (a `package.json` that gets a `name`, two Python folders that become one project) leaves its notes with their ids and their frozen paths in a folder that no planned note uses, where the run removes the folder's map and the notes link a map that is gone. Each such note, with its picture, moves to the folder its subject is planned in; it keeps its file name, which is unique in the vault, and everything written in it. A note moves only to a free place. The files are not touched here; the renames are returned like those of `carry_moves`.
- `fn file_stem_lower(path: &str) -> String` — the name of the note at a vault path: its file name without `.md`, lowercased, as the registry compares names.
- `fn movable(id: &str) -> Option<(&str, &str)>` — what a note describes, for the kinds of subject that can move: the kind and the name alone, without the place. `type:engine::pricing::Price` gives `("type", "Price")`.
- `carry_moves` — give each note whose subject moved to the planned note of that subject in its new place, so that what was written in it is kept. A subject that moves gets a new id, because the id names the place. The old note is then a note of something gone and the new one starts empty. Here the old entry takes the new id and the new path instead. Only a clear match counts: git saw the file move to the one planned note's file, or exactly one new note and one old note share kind and name. The note takes the planned file name of the new subject only when no other note has that name (compared without case): names are unique in the whole vault, because links resolve by name, and the old note may carry a name the registry made unique (`Motion Module (mui)`). Otherwise it keeps its own file name, which is unique, in the folder of the new subject. The files are not touched here. Returns the renames to make, old and new vault path, once the run can no longer fail before it writes.

## Depends on

- [[Generate Module]] — uses `CARRIED`, `Moved`
- [[Adopt Module]] — uses `planned_path`, `read_optional`
- [[Git]] — uses `Git`, `moves`
- [[cw-illustrate]] — uses `file_for`
- [[Error Module]] — uses `Result`
- [[Manifest Module]] — uses `body_hash`
- [[Plan Module]] — uses `Planned`
- [[VaultMeta]] — uses `VaultMeta`

## Used by

- [[Sync Module]] — from `carry`

## Tested by

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## See also

- [[_index]]
- [[cw-wiki]]
