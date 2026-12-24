---
tags: [core, cl-wiki, module]
---

# Moves Module

> Notes that follow their subject to another place in the code.

## What it does

When code moves, its note should move with it. A note's id names its subject and place, so a moved type or module gets a new id, and the old note would look like a note of something gone. This module matches such old notes to the new planned notes, so that what an agent or a person wrote is kept. It also moves the notes of a unit (a crate, package or project) that was renamed or whose folder changed, and it gives a note the name a fresh generation would give it when its old name was made unique with a folder it has left (`Pricing Module (shop)` after the package `shop` became `store`).

## Source

- `crates/cl-wiki/src/generate/moves.rs` — module `cl_wiki::generate::moves`

## How it works

`Run::carry` in the sync step calls three functions, in this order: `carry_moves`, `follow_units`, `requalify_names`. None touches files. They change the manifest and return renames, which the run applies later through `apply_renames`, once the drafts have passed the linter.

`carry_moves` handles subjects. It collects new planned notes of kind type, mod or pattern that the manifest lacks, and generated entries that are no longer planned. It groups both by kind and bare name (`movable`). The surest match comes first:

1. The one planned note is about the same first source file, so only the id changed (a manifest now names that file as the library's root).
2. git saw a source file of the old note move to one planned note's file.
3. There is exactly one old and one new candidate. This does not count for a subject that is still where it was: a module whose file exists, or a type its file still declares.

Anything else carries nothing; if written work would be left behind, the path goes to `report.possible_moves`. A matched entry takes the new id. It takes the new planned file name only when no other note has that name, ignoring case; otherwise `requalified` finds a name, or it keeps its own. An explained note whose subject left its file gets a `CARRIED` line in `behind`. A move is reported only when the note's path changed.

`follow_units` handles units. A generated note whose planned folder under `01-Core/` differs from its recorded one, and whose old folder no planned note still uses, moves to the new folder with its picture.

`requalify_names` renames notes in place. A note whose name carries another folder's name in brackets takes the plain name or its own folder's. `rename` refuses a target that is taken or exists on disk.

## Items

- `fn unit_subfolder(path: &str) -> Option<&str>` — the folder a vault path is in, when it is below a unit of `01-Core`.
- `follow_units` — A unit that changes its name or its folder (a `package.json` that gets a `name`, two Python folders that become one project) leaves its notes with their ids and their frozen paths in a folder that no planned note uses, where the run removes the folder's map and the notes link a map that is gone. Each such note, with its picture, moves to the folder its subject is planned in; it keeps its file name, which is unique in the vault, unless that names what the unit was (see `Places::renewed`), and everything written in it. A note moves only to a free place. The files are not touched here; the renames are returned like those of `carry_moves`.
- `requalify_names` — A note carried by an older CodeLore kept a name the registry had made unique with its old folder (`Graph Module (codewiki-app)` in the folder `codelore-app` after a package rename), or the name of its old package (`Tests of codewiki-app`). Each such note takes, in its own folder, the name a fresh generation would give it (see `Places::renewed`). A note whose name names its own folder, or does not come from a folder at all, keeps it: links in Obsidian depend on stable names. The files are not touched here; the renames are returned like those of `carry_moves`.
- `struct Places` — the paths and names the notes of the vault hold while notes move, and the renames made so far.
- `fn file_name(path: &str) -> &str` — the file name of the note at a vault path.
- `fn file_stem_lower(path: &str) -> String` — the name of the note at a vault path: its file name without `.md`, lowercased, as the registry compares names.
- `fn requalified(own_path: &str, title: &str, dir: &str, names: &HashSet<String>) -> Option<String>` — the file name a note takes in `dir`, the folder it is in or goes to, when its own name is one the registry made unique with another folder: the subject's `title` followed by a folder's last segment that is not `dir`'s (`Graph Module (codewiki-app)` in `01-Core/codelore-app`). The registry names a note after its own folder only, so such a name says where the note was. It takes the name a fresh generation would give it (`fresh_name`). `None` when its name does not come from another folder (a plain title, a counter, its own folder's segment), or when neither name is free: it then keeps its own, which is unique.
- `fn fresh_name(title: &str, dir: &str, names: &HashSet<String>) -> Option<String>` — the file name a fresh generation gives a note called `title` in `dir`: the plain title, or the title with `dir`'s last segment, whichever is free first in `names` (lowercased file stems).
- `pub(super) fn movable(id: &str) -> Option<(&str, &str)>` — what a note describes, for the kinds of subject that can move: the kind and the name alone, without the place. `type:engine::pricing::Price` gives `("type", "Price")`. A package and the startup flow of its program have no name that outlives a rename, and give an empty one: `crate:engine` is `("crate", "")`.
- `enum End<'a>` — where the subject of a note went, as far as anything tells.
- `struct Namesakes<'a>` — the planned notes and the old ones that share a kind and a name (see `movable`), while each of the old ones looks for its end.
- `fn path_as(own_path: &str, target: &Planned, names: &HashSet<String>) -> String` — the vault path for the old note at `own_path` as the planned note `target`: see `carry_moves`.
- `carry_moves` — give each note whose subject moved to the planned note of that subject in its new place, so that what was written in it is kept. A subject that moves gets a new id, because the id names the place. The old note is then a note of something gone and the new one starts empty. Here the old entry takes the new id and the new path instead. Only a clear match counts, the surest first: the one planned note is about the very file the old one is about, so that only the id changed (a manifest that names the library's root file); git saw the file move to the one planned note's file; or exactly one new note and one old note share kind and name. The last does not count for a subject that is still where it was (a module whose file is there, a type its file still declares): the new one of that name is another one. It never counts for a package and its startup flow, whose name is just what a rename changes: only the same manifest or entry file, or a file git saw move, says that the new one is the old one. A subject that stayed in its file did not move. Its explanation is not behind the code for that, and the report names a move only when the note itself went elsewhere. The note takes the planned file name of the new subject only when no other note has that name (compared without case): names are unique in the whole vault, because links resolve by name, and the old note may carry a name the registry made unique (`Motion Module (mui)`). Otherwise a name the registry made unique with the old folder takes the new folder's (see `requalified`), the note of a package or of its startup flow takes the new name with its folder (`fresh_name`), and any other keeps its own file name, which is unique, in the folder of the new subject. The files are not touched here. Returns the renames to make, old and new vault path, once the run can no longer fail before it writes.

## Depends on

- [[Generate Module]] — uses `CARRIED`, `Moved`
- [[Adopt Module]] — uses `planned_path`, `read_optional`
- [[Git]] — uses `Git`, `moves`
- [[cl-illustrate]] — uses `file_for`
- [[Error Module]] — uses `Result`
- [[Manifest Module]] — uses `body_hash`
- [[Registry Module]] — uses `sanitize_name`
- [[Sync Module]] — uses `TypesIn`

## Used by

- [[Sync Module]] — from `carry`, `pinned_ids`

## Tested by

- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/agentdocs.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/health.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`, `crates/cl-wiki/tests/pipeline/explained.rs`, `crates/cl-wiki/tests/pipeline/js_python_units.rs`, `crates/cl-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cl-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cl-wiki --test agentdocs
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test health
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The tests for moved and gone notes protect these promises. An explained note follows its subject to a new crate with its words and its picture, and keeps a reason in `behind` that says its subject moved. A type that moves between crates leaves the vault consistent: the old note is removed and the next runs write nothing. A move with two possible ends carries nothing. When git names the end of a move among several, that one is chosen, and the module note its owner edited moves with its file. A subject that only gets a new id in the same file keeps its explanation, is not marked behind and is not reported as moved. A module whose file stays is not carried to a new namesake elsewhere.

Name rules are tested too. A moved note never takes a name another note owns. A package renamed with `git mv` gives its notes the new package's name, the explanation stays, and a link an agent wrote follows. A vault that holds the old name in the new folder is repaired on the next sync.

The JavaScript and Python pipeline tests check that notes follow their unit when its folder changes, with what an agent wrote, and that an explained Python module survives a change of module path.

Unprotected: the pattern kind, a target place occupied by a file the manifest does not know, and the case where neither candidate name is free in `requalified`.

## Gotchas

- Nothing moves in an ambiguous case. Two old notes and one new, or the reverse, with no file or git evidence, carry nothing.
- Names are unique across the vault because links resolve by name. A moved note may therefore keep an old name like `Motion Module (mui)` instead of the new planned one.
- A name that names the note's own folder, a plain title or a counter is never changed by `requalify_names`; Obsidian links depend on stable names.
- A target path that exists on disk but is unknown to the manifest blocks the move.
- The functions return renames only. If the run fails before it writes, no file has moved.
- `follow_units` and `requalify_names` report a move only when written work is in the note; `carry_moves` reports every path change.

## See also

- [[_index]]
- [[cl-wiki]]
