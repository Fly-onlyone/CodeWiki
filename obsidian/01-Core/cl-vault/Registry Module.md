---
tags: [core, cl-vault, module]
---

# Registry Module

> The note-name registry.

## What it does

Keeps the list of note names for a vault. Links between notes use the title only, so every title must be unique and fixed before any note body is written. This module holds one [[Registry]] of entries, each with an id, a vault path and a kind, and the helper `sanitize_name` that turns a title into a safe file name.

## Source

- `crates/cl-vault/src/registry.rs` — module `cl_vault::registry`

## How it works

`sanitize_name` replaces characters that Obsidian or Windows forbid in names or link targets (brackets, pipe, hash, caret, colon, slashes, star, question mark, quote, angle brackets) with spaces. It collapses repeated spaces and trims dots at the ends. The `stem` helper takes the file name without `.md`. `folder` and `join` build and split vault paths for the lookup of `_index` maps.

The [[Registry]] keeps two maps: named notes under their lower-case stem, and map notes (`_HOME`, `_index`) under their path. `insert` refuses a stem that another path owns. `reserve` picks a free name: the plain title, then the title with the folder's last segment, then a counter.

The module also holds the private types of the stored form. `Place` says where an entry sits: under its name, or, for a map note, under its path. The registry keeps a set of places for each id, so `by_id` is one lookup instead of a scan; `put` keeps that index in step when an entry takes the place of another. `StoredRef` and its reading twin hold the two maps alone, which is all that is written to `registry.json` in the vault's metadata folder; the index by id is rebuilt when the file is read, and equality and `Debug` look at the two maps only.

## Items

- [[RegistryEntry]] — struct
- [[Registry]] — maps note names (file stem, compared case-insensitively because Windows file names and Obsidian links are) to entries.
- `enum Place` — where an entry is: under its name, or, for a map note, its path. Named entries come first, each group in key order, as in `Registry::entries`.
- `struct StoredRef<'a>` — the stored form of a `Registry`.
- `const FORBIDDEN: [char; 12]` — characters Obsidian or Windows forbid in file names or link targets.
- `pub fn sanitize_name(title: &str) -> String` — make a title safe to use as a file name and link target.
- `fn stem(path: &str) -> &str` — private function, returns `&str`; called by `Registry::insert`.
- `fn folder(path: &str) -> &str` — private function, returns `&str`; called by `Registry::resolve`.
- `fn join(dir: &str, file: &str) -> String` — private function, returns `String`; called by `Registry::resolve`.

And 1 more private item with no comment.

## Depends on

- [[RegistryEntry]] — uses `RegistryEntry`

## Used by

- [[Registry]] — from `Registry`, `deserialize`, `insert`, `put`
- [[Moves Module]] — from `fresh_name`, `of`, `renewed`, `requalified`
- [[Sync Module]] — from `freeze_names`, `judge_hand_notes`
- [[Decisions Module]] — from `create`
- [[Adopt Module]] — from `planned_path`
- [[Gone Module]] — from `dangling`

## Tested by

6 tests inline in `crates/cl-vault/src/registry.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`, `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/decisions.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/opening.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`
- and 11 more

```sh
cargo test -p cl-vault --lib registry::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
```

## What the tests protect

The inline tests work on a small registry in memory:

- A link target resolves by name, by vault path, and for map notes by their folder. A bare `_index` means the folder's own map, or the parent's map from a map note, and a loose note has no map.
- A name used twice is refused on insert. `reserve` hands out a unique name: first with the folder's last segment added, then with a counter.
- A lookup by id gives what a scan of the entries gives, also after an entry takes the place of another, when one id sits under two names and a map, and after a save and load.
- Titles are made safe as file names and link targets.
- A registry written out and read back is the same, and `Debug` prints the two maps alone.

Other suites reach the registry as a side effect. The manifest save writes `registry.json`, so every test that saves a vault runs it, including the tests in `crates/cl-wiki/tests/explanations/tests_section.rs`, which check no naming rule. The submit tests refuse a link to a note that does not exist, and one of them puts a folder where `registry.json` goes: the save fails and the note, its pictures and its record stay as they were. The move tests in `crates/cl-wiki/tests/pipeline/moves_and_gone.rs` check that a moved note or a renamed crate never takes a name another note owns, and takes its folder's name instead. A note named with its old package's folder takes the new one when the package is renamed. The API, briefing, decision and plugin tests do not check the naming rules.

Unprotected: lookups that differ only in letter case, the exact set of forbidden characters, and `reserve` with an empty folder or when the folder-qualified name is taken as well.

## Gotchas

- Names are compared in lower case, because Windows file names and Obsidian links ignore case.
- Sanitizing can make two different titles the same name. The registry's `reserve` solves that by adding the folder name or a counter.
- Map notes are not keyed by name. See [[Registry]].

## See also

- [[_index]]
- [[cl-vault]]
