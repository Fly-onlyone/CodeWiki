---
tags: [core, cl-vault]
---

# RegistryEntry

> A `RegistryEntry` is one line of the vault's note-name registry: the stable id of a note, its path in the vault (always with forward slashes, for example `01-Core/cl_core/Hashing.md`) and its kind.

## What it does

A `RegistryEntry` is one line of the vault's note-name registry: the stable id of a note, its path in the vault (always with forward slashes, for example `01-Core/cl_core/Hashing.md`) and its kind. Wikilinks name notes by title, so titles must be unique and fixed before any body is written; the registry is that fixed list, and each entry is how a name or an id is turned into a note.

## Source

- `crates/cl-vault/src/registry.rs` — definition of `RegistryEntry`

## How it works

The entry holds only data and derives equality and serialization. The `Registry` that owns the entries stores them under two maps: named notes by lower-case file stem, and map notes (`_HOME`, `_index`) by path, because every folder has an `_index`. `insert` refuses a second note with the same name at another path. `reserve` makes a free name for a title: the plain title first, then the title with the folder's last segment in brackets, then a counter. Lookups by name ignore case; lookups by id use an index that is rebuilt when a registry is read back, and the first entry in the order of `entries` answers when an id is held twice.

## Items

Declared as `pub struct RegistryEntry`.

## Depends on

- [[NoteKind]] — uses `NoteKind`

## Used by

- [[Registry]] — from `Registry`, `by_id`, `by_name`, `entries`
- [[Registry Module]] — from `Stored`, `StoredRef`
- [[VaultMeta]] — from `registry`, `save`
- [[Sync Module]] — from `reserve_paths`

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

The tests in the module promise: links resolve by name, by path and for map notes (`_index` means the note's own folder, or the parent's from a map note); duplicate names are rejected; reserved names get the folder qualifier and then a counter; a lookup by id agrees with a full scan, also after a path is replaced and when one id is held at several places; a registry round-trips through JSON; titles are cleaned for file names; and `Debug` shows the two maps only.

Many other suites use entries as part of a whole vault: explanations (also the section about tests), briefings, decisions, proposals through the server, and the plugin files. They would fail if entries were lost or renamed, but they do not check how entries are made. Nothing tests a corrupted registry file.

## Gotchas

- Names are compared in lower case, because Windows file names and Obsidian links are case-insensitive. Two notes whose titles differ only by case clash.
- The path must use forward slashes and be relative to the vault.
- The id survives a rename of the note; the path and name do not.
- Replacing an entry at the same place drops the old id from the id index; code that held the old id will not find it.

## See also

- [[_index]]
- [[Registry Module]]
