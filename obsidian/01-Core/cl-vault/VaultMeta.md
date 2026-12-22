---
tags: [core, cl-vault]
---

# VaultMeta

> Everything under `.codelore/`, loaded.

## What it does

The loaded state of a vault's metadata folder: the manifest plus a map of every [[NoteEntry]] by note id. Almost every part of CodeLore that touches notes loads it first, edits it in memory, and saves it back. The folder is `.codelore/`, or `.codewiki/` in a vault made before the rename; the code finds out which.

## Source

- `crates/cl-vault/src/manifest.rs` — definition of `VaultMeta`

## How it works

`dir` picks the metadata folder through `cl_core::vault_meta::dir`: a new vault gets `.codelore/`, and an old vault that already has `.codewiki/` keeps reading and writing it in place. The same folder is the base of the proposals folder.

`load` reads `manifest.json` and `notes.jsonl` from that folder. A missing file gives the default, so a new vault starts empty. A line that is not valid JSON is an error that names the line. A line that is valid JSON but not a note this version knows (an unknown kind, a missing field) is left out of `notes` and listed in `unreadable`, with the parser's reason, so a reader still shows the rest.

`load_for_change` is `load` plus a refusal while `unreadable` holds anything, and `save` refuses too, because writing back would drop those lines. Code that changes the wiki therefore loads with `load_for_change`. The refusal message is plain words for a banner: it names the first bad line, how many others are left out, and says to update CodeLore. It holds no parser text; that goes to the log as a warning.

`save` works in two steps. First it builds the text of all three files in memory: the entries one per line sorted by id, `registry.json` derived from the entries by `registry`, and `manifest.json`. A clash of two names fails here, before anything is written. Then it writes each text to a draft file in the metadata folder, and only when every draft is written does it rename the drafts over the old files, `manifest.json` last. A failed write or rename removes the drafts not yet used. `notes_for_source` returns the notes that cite a given source file, which is how a code change finds the notes it affects. `live_notes` counts the notes without a `gone` mark.

## Items

Declared as `pub struct VaultMeta`.

Members:

- `pub fn dir(vault: &Path) -> PathBuf` — the meta folder of `vault`: `.codelore/`, or `.codewiki/` in a vault made before the rename (`cl_core::vault_meta::dir`).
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
- [[Error Module]] — uses `Result`
- [[Vault Meta Module]] — uses `dir`
- [[NoteEntry]] — uses `NoteEntry`
- [[RegistryEntry]] — uses `RegistryEntry`

## Used by

- [[cl-wiki]] — from `a_c_project_gets_a_full_vault`, `a_command_block_in_run_it_locally_of_a_workflow_note_is_accepted`, `a_cpp_project_gets_a_full_vault`, `a_csharp_solution_gets_a_full_vault`
- [[Sync Module]] — from `carry`, `choose_leaving`, `covered_files`, `drop_unexplained_pictures`
- [[Explanations Module]] — from `all_waiting`, `approve_keeping_by`, `brief`, `fits_all`
- [[Query Module]] — from `find_entry`, `list_notes`, `notes_citing`, `read_note_as`
- [[Moves Module]] — from `carry_moves`, `follow_units`, `of`, `rename`
- [[Submit Module]] — from `Undo`, `apply`, `submit`, `take`
- [[Briefing Module]] — from `brief_for`, `other_project_briefing`, `stop`
- [[Edit Module]] — from `OwnWiki`, `file_note`, `open`

## Tested by

11 tests inline in `crates/cl-vault/src/manifest.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`, `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`, `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- [[Tests of cl-wiki (pipeline.rs)]] — `crates/cl-wiki/tests/pipeline.rs`
- and 8 more

```sh
cargo test -p cl-vault --lib manifest::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
cargo test -p cl-wiki --test pipeline
```

## What the tests protect

The inline tests of [[Manifest Module]] use a temporary folder as the vault. They hold in place that `save` then `load` returns an equal `VaultMeta`, that entries are written sorted by id with empty fields left out, that a vault with no metadata loads as empty, that `by_path` and `notes_for_source` find the right entries, and that a gone note and an older line without newer fields both load. A new vault gets `.codelore` and no `.codewiki`; an old vault with `.codewiki` is read and written in place. They also check that a line of an unknown kind is left out and listed, that `load_for_change` and `save` then refuse and leave the file as it was, and that a garbled line fails the load. On Windows one test saves while another program holds a mapped view of all three files, as git does, and checks that the save goes through and leaves no draft behind.

The submit tests of [[Tests of cl-wiki]] rely on the same save: one makes `registry.json` a folder so the save fails, and checks that the note and its entry stay as they were. The sync, brief, submit, proposal and API tests of [[Tests of cl-wiki (pipeline.rs)]], [[Tests of cl-wiki]] and [[Tests of cl-server (api.rs)]] all load and save this state, so a broken save shows up in many places at once. The API tests check that a future-kind line does not hide the other notes, and the briefing tests that `live_notes` is the count the briefing and status show.

Unprotected: two writers at once, the order of the renames when one fails half-way, a name clash inside `save`, and the drafts of a crashed process.

## Gotchas

- The whole set of entries is held in memory, and `save` rewrites all three files each time. Two writers at once can overwrite each other, although each save uses draft names of its own, so they never write into one draft.
- Files are replaced by rename, never cut short and written again. On Windows a program that maps a file blocks cutting it short (git does this for files over 32 KB); a rename over it still works.
- A failure while writing drafts leaves the old files whole. A failed rename part-way can leave some files new and some old, which is why `manifest.json` goes last: it never records a sync that the notes lack.
- A crash can leave `.draft` files in the metadata folder.
- A vault made before the rename keeps its `.codewiki` folder until the `migrate-vault` command renames it.
- `by_path` and `notes_for_source` scan every entry, so they are linear in the number of notes.
- `registry` fails if two entries clash in name, and then `save` fails before writing anything.
- `load` shows a wiki written by a newer CodeLore with some notes missing, but nothing can change it until CodeLore is updated.
- `live_notes` leaves out notes kept after their code is gone, so it is smaller than the entry count.
- Lines written before newer fields existed still load, because those fields default.

## See also

- [[_index]]
- [[Manifest Module]]
