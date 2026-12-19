---
tags: [core, cw-wiki, module]
---

# Moves Module

> Notes that follow their subject to another place in the code.

## What it does

When code moves, its note should move with it. A note's id names its subject and place, so a moved type or module gets a new id, and the old note would look like a note of something gone. This module matches such old notes to the new planned notes, so that what an agent or a person wrote is kept. It also moves the notes of a unit (a crate, package or project) that was renamed or whose folder changed.

## Source

- `crates/cw-wiki/src/generate/moves.rs` — module `cw_wiki::generate::moves`

## How it works

`Run::carry` in the sync step calls both functions. They do not touch files. They change the manifest and return a list of renames, old and new vault path, for the run to apply later.

`follow_units` handles units. For each generated note whose planned folder under `01-Core/` differs from its recorded folder, and whose old folder no planned note still uses, it plans a move to the new folder. The file name stays. If the target path is taken, the note is left alone. A picture file moves with its note. A move is reported only when someone wrote in the note.

`carry_moves` handles subjects. It collects fresh planned notes of kind type, mod or pattern that the manifest lacks, and generated entries that are no longer planned. It groups both by kind and bare name (`movable`). An old entry matches a fresh note in one of two ways: git saw one of its source files move to that note's file, or there is exactly one old and one new candidate. Anything else is ambiguous and carries nothing; if written work would be left behind, the path is added to `report.possible_moves`.

The entry takes the new id. It takes the new planned file name only when no other note has that name, ignoring case. Otherwise it keeps its own file name in the new folder. An explained note gets a `CARRIED` line in `behind`, so a writer checks it against the new place.

## Items

- `fn unit_subfolder(path: &str) -> Option<&str>` — the folder a vault path is in, when it is below a unit of `01-Core`.
- `follow_units` — A unit that changes its name or its folder (a `package.json` that gets a `name`, two Python folders that become one project) leaves its notes with their ids and their frozen paths in a folder that no planned note uses, where the run removes the folder's map and the notes link a map that is gone. Each such note, with its picture, moves to the folder its subject is planned in; it keeps its file name, which is unique in the vault, unless the registry made it unique with the old folder (see `requalified`), and everything written in it. A note moves only to a free place. The files are not touched here; the renames are returned like those of `carry_moves`.
- `requalify_names` — A note carried by an older CodeLore kept a name the registry had made unique with its old folder (`Graph Module (codewiki-app)` in the folder `codelore-app` after a package rename). Each such note takes, in its own folder, the name a fresh generation would give it (see `requalified`). A note whose name names its own folder, or does not come from a folder at all, keeps it: links in Obsidian depend on stable names. The files are not touched here; the renames are returned like those of `carry_moves`.
- `struct Places` — the paths and names the notes of the vault hold while notes move, and the renames made so far.
- `fn file_stem_lower(path: &str) -> String` — the name of the note at a vault path: its file name without `.md`, lowercased, as the registry compares names.
- `fn requalified(own_path: &str, title: &str, dir: &str, names: &HashSet<String>) -> Option<String>` — the file name a note takes in `dir`, the folder it is in or goes to, when its own name is one the registry made unique with another folder: the subject's `title` followed by a folder's last segment that is not `dir`'s (`Graph Module (codewiki-app)` in `01-Core/codelore-app`). The registry names a note after its own folder only, so such a name says where the note was. It takes the name a fresh generation would give it: the plain title, or the title with `dir`'s segment, whichever is free first in `names` (lowercased file stems). `None` when its name does not come from another folder (a plain title, a counter, its own folder's segment), or when neither name is free: it then keeps its own, which is unique.
- `fn movable(id: &str) -> Option<(&str, &str)>` — what a note describes, for the kinds of subject that can move: the kind and the name alone, without the place. `type:engine::pricing::Price` gives `("type", "Price")`.
- `carry_moves` — give each note whose subject moved to the planned note of that subject in its new place, so that what was written in it is kept. A subject that moves gets a new id, because the id names the place. The old note is then a note of something gone and the new one starts empty. Here the old entry takes the new id and the new path instead. Only a clear match counts: git saw the file move to the one planned note's file, or exactly one new note and one old note share kind and name. The note takes the planned file name of the new subject only when no other note has that name (compared without case): names are unique in the whole vault, because links resolve by name, and the old note may carry a name the registry made unique (`Motion Module (mui)`). Otherwise a name the registry made unique with the old folder takes the new folder's (see `requalified`), and any other keeps its own file name, which is unique, in the folder of the new subject. The files are not touched here. Returns the renames to make, old and new vault path, once the run can no longer fail before it writes.

## Depends on

- [[Generate Module]] — uses `CARRIED`, `Moved`
- [[Adopt Module]] — uses `planned_path`, `read_optional`
- [[Git]] — uses `Git`, `moves`
- [[cw-illustrate]] — uses `file_for`
- [[Error Module]] — uses `Result`
- [[Manifest Module]] — uses `body_hash`
- [[Registry Module]] — uses `sanitize_name`
- [[Plan Module]] — uses `Planned`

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

## What the tests protect

The moves and gone pipeline tests protect these promises. An explained note follows its subject to a new place with its words and its picture, and keeps a reason in `behind` that says its subject moved. A type that moves between crates leaves the vault consistent: the old note is removed and the next runs write nothing. A move with two possible ends carries nothing and the old note is treated as a note of something gone. When git names the end of a move among several, that one is chosen and the owner's edited module note moves with its file. A moved note keeps a file name that is unique in the vault, even when the plain planned name is taken by another note.

The unit tests check that notes follow their unit when its folder changes, with what an agent wrote and a quiet next run, and that an explained Python module survives a change of module path, which changes its id.

The explained-note and test-suite tests keep a note in place by its id, so they do not use these functions. The health, decisions and agent-docs tests move nothing, so they only show that an unmoved note stays where it is.

Unprotected: the pattern kind, the rename of a picture file on a unit move, and a target place occupied by a file the manifest does not know.

## Gotchas

- Nothing moves on the ambiguous case. Two old notes and one new, or the reverse, with no git evidence, carry nothing.
- Names are unique across the vault because links resolve by name. A moved note may therefore keep an old name like `Motion Module (mui)` instead of the new planned one.
- A target path that exists on disk but is unknown to the manifest blocks the move.
- The functions return renames only. If the run fails before it writes, no file has moved.

## See also

- [[_index]]
- [[cw-wiki]]
