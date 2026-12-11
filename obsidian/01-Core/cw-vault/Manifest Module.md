---
tags: [core, cw-vault, module]
---

# Manifest Module

> Machine metadata stored in `obsidian/.codewiki/`.

## What it does

Defines and stores the bookkeeping CodeWiki keeps about a vault. Notes carry only a `tags` frontmatter, so everything else the generator must remember sits in a folder of plain files under the vault: which source files a note cites and their hashes, the hash of the note as written, whether a person or an agent touched it, and which proposals were rejected. [[VaultMeta]] loads and saves it all. The files are sorted text, so they diff and merge cleanly in git.

## Source

- `crates/cw-vault/src/manifest.rs` — module `cw_vault::manifest`

## How it works

Three files are written under the metadata folder:

- `manifest.json` holds one `Manifest`: schema number, template pack and version, and the last commit the vault was brought up to date with.
- `notes.jsonl` holds one JSON line per [[NoteEntry]], sorted by note id. Empty fields are left out.
- `registry.json` is derived from the entries on every save, so it can never disagree with them. It feeds the [[Registry]] that resolves links.

`VaultMeta::load` reads these. A missing file is not an error: a vault with no metadata loads as the empty default. A line of `notes.jsonl` that cannot be parsed is an error that names the line number.

Each entry has an `Origin` (`Generated` or `Adopted`), its [[SourceRef]] list, a `body_hash` and an `input_hash`. `body_hash` hashes the note text after normalizing it, so line-ending changes do not count as edits. `Explained` records what an agent wrote and the files and hashes it wrote from. `behind` holds the reasons an explanation may be out of date. `cited` and `gone` serve notes that CodeWiki did not write: `cited` lists the repository paths such a note names, and `gone` says why a note stays although what it describes has left the repository (a pending retire proposal, kept as history, deletion not committed yet, or git could not restore it). `live_notes` counts only notes that are not gone. [[Lifecycle Module]] reads these fields to decide what may be rewritten.

## Items

- `pub const MANIFEST_SCHEMA: u32` — public constant; used by `Manifest::default`.
- `pub struct Manifest` — public struct; used by `VaultMeta`.
- `pub enum Origin` — public enum; used by `NoteEntry`, `NoteInfo`.
- [[SourceRef]] — A source file a note describes, with the content hash seen at generation.
- `pub struct Explained` — what a coding agent explained a note from.
- [[Gone]] — why a note is still in the vault although what it describes is gone from the repository.
- [[NoteEntry]] — struct
- `pub fn body_hash(text: &str) -> String` — hash used to tell whether a note changed on disk.
- `pub struct Unreadable` — A line of `notes.jsonl` this version cannot read, likely written by a newer CodeWiki.
- [[VaultMeta]] — everything under `.codewiki/`, loaded.

## Depends on

- [[Hash Module]] — uses `normalize_text`, `sha256_hex`
- [[Error Module]] — uses `Result`
- [[SourceRef]] — uses `SourceRef`

## Used by

- [[cw-wiki]] — from `a_brief_says_which_sections_are_the_agents`, `a_code_change_refreshes_the_facts_and_keeps_the_explanation`, `a_note_its_owner_edited_gets_a_proposal_and_is_not_written`, `a_submission_is_woven_into_the_note_and_recorded`
- [[Proposal Module]] — from `Offer`, `Proposal`, `approve_by`, `create_as`
- [[Explanations Module]] — from `brief`, `record`, `untouched`
- [[Submit Module]] — from `check_base`, `explained`, `submit`
- [[VaultMeta]] — from `VaultMeta`, `load`, `save`
- [[Moves Module]] — from `carry_moves`, `follow_units`
- [[Sync Module]] — from `choose_leaving`, `judge_hand_notes`
- [[Gone Module]] — from `after_removal`, `retire`

## Tested by

8 tests inline in `crates/cw-vault/src/manifest.rs`.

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

The inline tests use a temporary folder as the vault. They hold in place that saved metadata loads back equal, that a vault with no metadata loads as the empty default, that lookups by path and by source find the right entries, that `body_hash` ignores line endings, that a gone note is remembered across a save and an older line without the field still loads, and that the `tested` flag is written only when set, so notes of untested code leave no extra field in the file.

The other tests reach this module only through its users. [[Tests of cw-wiki (pipeline.rs)]] and [[Tests of cw-wiki]] run whole syncs, submits and briefs and read the manifest back, so they prove that `explained`, `behind` and the hashes are written at the right moment. The API tests do the same through the HTTP routes.

Unprotected: a line of `notes.jsonl` that does not parse (the error that names the line), the rewrite of `registry.json` on each save, the sort order of the file, `rejected_inputs`, `cited`, `illustration` and `test_sources` on their own, and a manifest with another schema number.

## Gotchas

- Loading and saving rewrite the whole file set each time. Save writes `registry.json` too, even though nobody edits it by hand.
- `body_hash` ignores CRLF versus LF. A note saved with Windows line endings is not seen as edited.
- `rejected_inputs` is permanent memory: an input a person rejected is never proposed again.
- Setting `explained` changes how the note is rewritten later. Rules then write only the sections the agent did not write.
- `Explained` keeps, for each file a writer read, the hash it had then. A submit of only some sections keeps the files of the sections it leaves alone, as they read then, so `behind` can list a file even straight after a submit.
- A file too large to hash is recorded without a hash. It counts as changed only once it is gone.
- A broken line in `notes.jsonl` stops the whole load, so a bad merge in git must be fixed by hand.
- Newer fields such as `gone` and `cited` are optional on load, so an older line still reads. A line written by a newer version has no such guarantee in reverse.
- A gone note stays in the vault but is not counted by `live_notes`.

## See also

- [[_index]]
- [[cw-vault]]
