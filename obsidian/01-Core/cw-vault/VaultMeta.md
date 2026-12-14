---
tags: [core, cw-vault]
---

# VaultMeta

> Everything under `.codewiki/`, loaded.

## What it does

The loaded state of a vault's metadata folder: the manifest plus a map of every [[NoteEntry]] by note id. Almost every part of CodeWiki that touches notes loads it first, edits it in memory, and saves it back.

## Source

- `crates/cw-vault/src/manifest.rs` — definition of `VaultMeta`

## How it works

`load` reads `manifest.json` and `notes.jsonl` from the metadata folder. A missing file gives the default, so a new vault starts empty. A line that is not valid JSON is an error that names the line. A line that is valid JSON but not a note this version knows (an unknown kind, a missing field) is left out of `notes` and listed in `unreadable`, so a reader still shows the rest.

`load_for_change` is `load` plus a refusal while `unreadable` holds anything, and `save` refuses too, because writing back would drop those lines. Code that changes the wiki therefore loads with `load_for_change`.

`save` creates the folder, writes the manifest, writes the entries one per line sorted by id, and writes `registry.json`, derived from the entries by `registry` so the two cannot disagree. `by_path` and `notes_for_source` search the entries; `notes_for_source` returns the notes that cite a given source file, which is how a code change finds the notes it affects. `live_notes` counts the notes that describe something: those without a `gone` mark. `dir` gives the metadata folder path and is also the base of the proposals folder.

## Items

Declared as `pub struct VaultMeta`.

Members:

- `pub fn dir(vault: &Path) -> PathBuf` — public method, returns `PathBuf`; called by `VaultMeta::load`, `VaultMeta::save`, `proposals_dir`.
- `pub fn load(vault: &Path) -> Result<Self>` — load metadata; a vault with none yields the default (empty) state. A line that parses as JSON but not as a note (an unknown kind, a missing field) is listed in `unreadable` so a reader still shows the rest; a line that is not valid JSON fails the load.
- `pub fn load_for_change(vault: &Path) -> Result<Self>` — load metadata to change it. Refuses when a line was left out, since writing the wiki back would lose that line.
- `fn refuse_if_unreadable(&self) -> Result<()>` — private method, returns `Result<()>`; called by `VaultMeta::load_for_change`, `VaultMeta::save`.
- `pub fn save(&self, vault: &Path) -> Result<()>` — write metadata. `registry.json` is derived from the note entries so the two can never disagree. Each file is written whole under another name and then put in place of the old one; it is never cut short and written again. Another program may be reading the old file: git maps a file over 32 KB to hash it, and Windows refuses to cut a mapped file short (os error 1224). All drafts are written before any file is replaced, so a failed write leaves the old files whole, and `manifest.json` goes last, so it never records a sync that the notes lack.
- `pub fn registry(&self) -> Result<Registry>` — build the name registry from the note entries.
- `pub fn live_notes(&self) -> usize` — how many notes the wiki has: those that describe something. A note kept after what it describes went is in the vault and not of the wiki, whatever the reason it stays for.
- `pub fn by_path(&self, path: &str) -> Option<&NoteEntry>` — public method, returns `Option<&NoteEntry>`.
- `pub fn notes_for_source(&self, source_path: &str) -> Vec<&NoteEntry>` — ids of notes that cite `source_path`.

## Depends on

- [[Manifest Module]] — uses `Json`, `Manifest`, `Unreadable`, `default`
- [[Error]] — uses `external`, `invalid`, `io`
- [[Registry]] — uses `Registry`, `entries`, `new`
- [[cw-core]] — uses `MANIFEST_DIR`
- [[Error Module]] — uses `Result`
- [[Registry Module]] — uses `RegistryEntry`
- [[NoteEntry]] — uses `NoteEntry`

## Used by

- [[cw-wiki]] — from `a_c_project_gets_a_full_vault`, `a_command_block_in_run_it_locally_of_a_workflow_note_is_accepted`, `a_cpp_project_gets_a_full_vault`, `a_csharp_solution_gets_a_full_vault`
- [[Sync Module]] — from `carry`, `choose_leaving`, `covered_files`, `drop_unexplained_pictures`
- [[Explanations Module]] — from `all_waiting`, `approve_keeping_by`, `brief`, `fits_all`
- [[Query Module]] — from `find_entry`, `list_notes`, `notes_citing`, `read_note_as`
- [[Briefing Module]] — from `brief_for`, `other_project_briefing`, `stop`
- [[Edit Module]] — from `OwnWiki`, `file_note`, `open`
- [[Gone Module]] — from `after_removal`, `keep_all`, `retire`
- [[cw-server]] — from `repo_with_proposals`, `test_routes_name_the_suite_note`

## Tested by

9 tests inline in `crates/cw-vault/src/manifest.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/proposals.rs`, `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/briefing.rs`, `crates/cw-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cw-wiki/tests/explanations/queue.rs`, `crates/cw-wiki/tests/explanations/submit.rs`, `crates/cw-wiki/tests/explanations/tests_section.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`
- and 8 more

```sh
cargo test -p cw-vault --lib manifest::
cargo test -p cw-server --test api
cargo test -p cw-wiki --test briefing
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The inline tests of [[Manifest Module]] use a temporary folder as the vault. They hold in place that `save` then `load` returns an equal `VaultMeta`, that a vault with no metadata loads as empty, that `by_path` and `notes_for_source` find the right entries, and that a gone note and an older line without newer fields both load. They also check that a line of an unknown kind is left out and listed, that `load_for_change` and `save` then refuse and leave the file as it was, and that a garbled line fails the load.

Every sync, brief, submit, proposal and API test of [[Tests of cw-wiki (pipeline.rs)]], [[Tests of cw-wiki]] and [[Tests of cw-server (api.rs)]] loads and saves this state, so a broken save shows up as a wrong note state in many places at once. The pipeline and explanation tests also hold that a changed source marks the notes that cite it, which depends on `notes_for_source`.

Unprotected: the failure of `save` when two entries clash in name (and the files already written before it), two writers at once, and that `live_notes` leaves out gone notes in the numbers the app shows.

## Gotchas

- The whole set of entries is held in memory, and `save` rewrites all three files each time. Two writers at once can overwrite each other.
- `by_path` and `notes_for_source` scan every entry, so they are linear in the number of notes.
- `registry` can fail if two entries clash in name, and then `save` fails too, after `manifest.json` and `notes.jsonl` are already written.
- `load` shows a wiki written by a newer CodeWiki with some notes missing, but nothing can change it until CodeWiki is updated.
- `live_notes` leaves out notes kept after their code is gone, so it is smaller than the entry count.
- Entries are written sorted, which keeps git diffs small and stable. Lines written before newer fields existed still load, because those fields default.

## See also

- [[_index]]
- [[Manifest Module]]
