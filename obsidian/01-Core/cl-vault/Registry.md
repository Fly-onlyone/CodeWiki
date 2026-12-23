---
tags: [core, cl-vault]
---

# Registry

> Maps note names (file stem, compared case-insensitively because Windows file names and Obsidian links are) to entries.

## What it does

The table of all note names in a vault. It answers one question: which note does this link target mean? Ordinary notes are keyed by file stem, compared in lower case. Map notes (`_index` and `_HOME`) are keyed by their path instead, since every folder has an `_index`. The linter and the generator both use it, so a link that does not resolve here is reported as an error.

## Source

- `crates/cl-vault/src/registry.rs` — definition of `Registry`

## How it works

`insert` adds an entry. A second ordinary note with the same lower-case stem and another path is an error. `reserve` picks a free name for a new title: the plain title, then the title with the folder's last segment in parentheses, then the title with a counter (2, 3, and so on). It records the choice at once, so later calls see it.

`resolve` takes a link target and the path of the note that holds the link:

- A target with a slash is read as a vault path.
- `_index` means the map of the note's own folder. From a map note it means the parent folder's map.
- `_HOME` means the root map.
- Anything else is looked up by name, ignoring case.

`by_id` finds a note by its id through a small index kept beside the two maps. Every link of every note names its target by id, so a scan of all entries for each link would grow with notes times links. `put` is the one place that writes an entry; it moves the index along, and drops the id of an entry it replaces. When an id sits under several places, `by_id` answers with the first in the order of `entries`, the same one a scan would find.

The index is not stored and not compared. Saving writes the two maps alone, and reading rebuilds the index from them.

`entries` lists named notes first, then maps, each in path order. `VaultMeta::registry` in [[VaultMeta]] builds the registry from the note entries.

## Items

Declared as `pub struct Registry`.

Members:

- `fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result` — public method, returns `std::fmt::Result`.
- `fn eq(&self, other: &Self) -> bool` — public method, returns `bool`.
- `fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>` — public method, returns `std::result::Result<S::Ok, S::Error>`.
- `fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error>` — public method, returns `std::result::Result<Self, D::Error>`.
- `pub fn new() -> Self` — public method, returns `Self`; called by `VaultMeta::registry`, `reserve_paths`.
- `fn put(&mut self, place: Place, entry: RegistryEntry)` — put `entry` at `place`, in place of the entry there, if any.
- `pub fn insert(&mut self, entry: RegistryEntry) -> Result<()>` — register a note. Fails when another note already owns the name.
- `pub fn reserve(&mut self, id: &str, dir: &str, title: &str, kind: NoteKind) -> RegistryEntry` — reserve a unique name for `title` in `folder`, appending the folder's last segment and then a counter when the plain title is taken.
- `pub fn by_name(&self, name: &str) -> Option<&RegistryEntry>` — public method, returns `Option<&RegistryEntry>`.
- `pub fn by_id(&self, id: &str) -> Option<&RegistryEntry>` — the entry of the note `id`; the first in `Registry::entries` when several have it.
- `pub fn contains_name(&self, name: &str) -> bool` — public method, returns `bool`.
- `pub fn entries(&self) -> impl Iterator<Item = &RegistryEntry>` — all entries, named notes first, each group in path order.
- `pub fn len(&self) -> usize` — public method, returns `usize`; called by `Registry::is_empty`.
- `pub fn is_empty(&self) -> bool` — public method, returns `bool`; called by `Registry::put`, `Registry::reserve`.
- `pub fn resolve(&self, target: &str, from_path: &str) -> Option<&RegistryEntry>` — resolve a wikilink target written in the note at `from_path`.

## Depends on

- [[Registry Module]] — uses `Place`, `Stored`, `StoredRef`, `folder`
- [[Error Module]] — uses `Result`
- [[Error]] — uses `invalid`
- [[NoteKind]] — uses `NoteKind`
- [[RegistryEntry]] — uses `RegistryEntry`

## Used by

- [[RenderCtx]] — from `RenderCtx`, `link`, `name`, `new`
- [[Lint Module]] — from `link_resolution_rate`, `lint`, `lint_links`
- [[Sync Module]] — from `render_drafts`, `reserve_paths`
- [[VaultMeta]] — from `registry`, `save`
- [[Submit Module]] — from `faults`
- [[Generate Module]] — from `Links`
- [[Gone Module]] — from `dangling`
- [[Render Module]] — from `the_functions_of_each_note_are_the_ones_a_pass_over_all_symbols_finds`

## Tested by

6 tests inline in `crates/cl-vault/src/registry.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`, `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/decisions.rs`, `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- and 10 more

```sh
cargo test -p cl-vault --lib registry::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test decisions
cargo test -p cl-wiki --test explanations
```

## What the tests protect

The inline tests work on a sample vault (home map, two folder maps, one ordinary note) and hold the naming promises.

- Resolution: a name resolves from any note; `_index` means the note's own folder map, and from a map note the parent's map; `_HOME` means the root map; a path with a slash resolves by path; an unknown name and a bare `_index` from a note outside any folder give nothing.
- Uniqueness: a second ordinary note with the same name in another folder is refused. `reserve` hands out the title, then the title with the folder's last segment, then a counter, and records each choice.
- Lookup by id: it gives what a scan of the entries gives, for a missing id and an empty one too. This holds after an entry is replaced by another id at the same path, when one id sits under two names and a map, after `reserve`, and after a registry is written and read back.
- Saving: a registry written as JSON reads back equal, and `Debug` prints the two maps alone.

The larger suites reach the registry only as a side effect. The manifest save derives `registry.json` from the note entries, so every test that saves a vault runs it, and the submit tests rely on it to refuse a link to a missing note. One submit test makes the save fail by putting a folder where `registry.json` belongs, and checks that the note, its pictures and its record are put back as they were. The tests about the section on tests, and the API, briefing, decision and plugin tests, check no registry rule by themselves.

Unprotected: lookups that differ only in letter case, `by_name` and `contains_name` alone, the order of `entries`, and reading a damaged or older registry file.

## Gotchas

- A bare `_index` link in a note outside any folder resolves to nothing.
- Lookups ignore case, but the stored path keeps its case.
- `reserve` changes the registry even if the caller later drops the note.
- The registry is saved as `registry.json`, but it is rebuilt from the note entries on every save. Editing the file by hand has no lasting effect.
- `Debug` is written by hand and prints the two maps alone, as the derived one did before the index by id existed. The index is left out of the output, so a printed registry looks the same as before.

## See also

- [[_index]]
- [[Registry Module]]
