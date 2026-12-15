---
tags: [core, cw-vault, module]
---

# Registry Module

> The note-name registry.

## What it does

Keeps the list of note names for a vault. Links between notes use the title only, so every title must be unique and fixed before any note body is written. This module holds one [[Registry]] of entries, each with an id, a vault path and a kind, and the helper `sanitize_name` that turns a title into a safe file name.

## Source

- `crates/cw-vault/src/registry.rs` — module `cw_vault::registry`

## How it works

`sanitize_name` replaces characters that Obsidian or Windows forbid in names or link targets (brackets, pipe, hash, colon, slashes and a few more) with spaces. It collapses repeated spaces and trims dots at the ends. The `stem` helper takes the file name without `.md`. `folder` and `join` build and split vault paths for the lookup of `_index` maps. The [[Registry]] uses them to insert, reserve and resolve names.

## Items

- `pub struct RegistryEntry` — public struct; used by `Registry`, `Registry::by_id`, `Registry::by_name`, `Registry::entries` and 6 more.
- [[Registry]] — maps note names (file stem, compared case-insensitively because Windows file names and Obsidian links are) to entries.
- `const FORBIDDEN: [char; 12]` — characters Obsidian or Windows forbid in file names or link targets.
- `pub fn sanitize_name(title: &str) -> String` — make a title safe to use as a file name and link target.
- `fn stem(path: &str) -> &str` — private function, returns `&str`; called by `Registry::insert`.
- `fn folder(path: &str) -> &str` — private function, returns `&str`; called by `Registry::resolve`.
- `fn join(dir: &str, file: &str) -> String` — private function, returns `String`; called by `Registry::resolve`.

## Depends on

- [[NoteKind]] — uses `NoteKind`

## Used by

- [[Registry]] — from `Registry`, `by_id`, `by_name`, `entries`
- [[Sync Module]] — from `freeze_names`, `judge_hand_notes`, `reserve_paths`
- [[VaultMeta]] — from `registry`, `save`
- [[Decisions Module]] — from `create`
- [[Adopt Module]] — from `planned_path`
- [[Gone Module]] — from `dangling`

## Tested by

4 tests inline in `crates/cw-vault/src/registry.rs`.

- [[Tests of codewiki]] — `crates/codewiki/tests/plugins.rs`
- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/proposals.rs`, `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`
- and 10 more

```sh
cargo test -p cw-vault --lib registry::
cargo test -p codewiki --test plugins
cargo test -p cw-server --test api
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
```

## What the tests protect

The inline tests work on a small registry in memory and hold the naming promises:

- A link target resolves by name, by vault path, and for map notes by their folder. A bare `_index` means the folder's own map, or the parent's map when written from a map note, and a loose note has no map.
- A name used twice is refused on insert. `reserve` hands out a unique name when a title is taken: first with the folder's last segment added, then with a counter.
- Titles are made safe as file names and link targets.
- A registry written out and read back is the same.

Other suites reach the registry only as a side effect. The manifest save derives `registry.json` from the entries, so every test that saves a vault runs it, and the submit tests rely on the registry to refuse a link to a note that does not exist. The move test in `crates/cw-wiki/tests/pipeline/moves_and_gone.rs` is the one that checks a naming outcome: a note that moves keeps a name that is unique in the vault, instead of failing with a duplicate name. The API, briefing, decision and plugin tests do not check the naming rules.

Unprotected: lookups that differ only in letter case, the exact set of forbidden characters (the test uses only a few), and `reserve` with an empty folder or when the folder-qualified name is taken as well.

## Gotchas

- Names are compared in lower case, because Windows file names and Obsidian links ignore case.
- Sanitizing can make two different titles the same name. The registry's `reserve` solves that by adding the folder name or a counter.
- Map notes are not keyed by name. See [[Registry]].

## See also

- [[_index]]
- [[cw-vault]]
