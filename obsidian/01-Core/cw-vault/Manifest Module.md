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

`VaultMeta::load` reads these. A missing file is not an error: a vault with no metadata loads as the empty default. A line that is not valid JSON fails the load with its line number. A line that is valid JSON but not a note this version knows (an unknown kind, a missing field, as a newer CodeWiki may write) is left out of `notes` and listed in `unreadable`, with the parser's reason. `save` and `load_for_change` refuse while any such line exists, because writing back would lose it. The refusal is a fixed sentence from `refusal`: the line number, how many more lines are left out, and "Update CodeWiki to change this wiki". The parser's reason goes to the log only.

`save` writes each file whole under a draft name of its own, then renames it over the old file. All drafts are written first and `manifest.json` is replaced last. So a failed write leaves the old files whole, the manifest never records a sync that the notes lack, and a program that has a file mapped (git does for files over 32 KB) cannot block the save on Windows.

Each entry has an `Origin`, its [[SourceRef]] list, a `body_hash` and an `input_hash`. `Explained` records what an agent wrote and the files it wrote from. [[Lifecycle Module]] reads these fields to decide what may be rewritten.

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
- `fn refusal(line: usize, more: &str) -> String` — what a user is told when a line of `notes.jsonl` cannot be read: where it is, and what to do. `more` is empty or says how many other lines are left out too. It holds no parser error.
- [[VaultMeta]] — everything under `.codewiki/`, loaded.

## Depends on

- [[Hash Module]] — uses `normalize_text`, `sha256_hex`
- [[Error Module]] — uses `Result`
- [[SourceRef]] — uses `SourceRef`

## Used by

- [[cw-wiki]] — from `a_brief_says_which_sections_are_the_agents`, `a_code_change_refreshes_the_facts_and_keeps_the_explanation`, `a_note_its_owner_edited_gets_a_proposal_and_is_not_written`, `a_submission_is_woven_into_the_note_and_recorded`
- [[Proposal Module]] — from `Offer`, `Proposal`, `approve_by`, `create_as`
- [[VaultMeta]] — from `VaultMeta`, `load`, `refuse_if_unreadable`, `save`
- [[Explanations Module]] — from `brief`, `record`, `untouched`
- [[Submit Module]] — from `check_base`, `explained`, `submit`
- [[Moves Module]] — from `carry_moves`, `follow_units`
- [[Sync Module]] — from `choose_leaving`, `judge_hand_notes`
- [[Gone Module]] — from `after_removal`, `retire`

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

The inline tests use a temporary folder as the vault. They hold in place that saved metadata loads back equal, that entries are written sorted by id with empty fields left out, that a vault with no metadata loads as the empty default, that lookups by path and by source find the right entries, and that `body_hash` ignores line endings. A gone note is remembered across a save and an older line without the field still loads. The `tested` flag is written only when set.

A line of an unknown kind is left out and listed with its line number. Loading for change is refused and the file stays untouched. The refusal names the line and says to update CodeWiki, and it quotes nothing of the parser's reason. A line that is not JSON still fails the load. On Windows a save goes through while another program maps all three files, and leaves no draft behind.

The other tests reach this module through its users. The wiki tests run whole syncs, submits and briefs and read the manifest back, so they prove that `explained`, `behind` and the hashes are written at the right moment. One makes the save of the record fail, by putting a folder where `registry.json` goes, and expects the note and its pictures to be put back as they were. The API tests read the manifest through the HTTP routes, including a line from a newer version that must not hide the other notes.

Unprotected: the content of `registry.json` on its own, `rejected_inputs`, `illustration` and `test_sources` on their own, a failure on the rename of the second or third file, the count "and N more" for several unreadable lines, and a manifest with another schema number.

## Gotchas

- A save rewrites the whole file set each time, `registry.json` too, even though nobody edits it by hand.
- `body_hash` ignores CRLF versus LF. A note saved with Windows line endings is not seen as edited.
- `rejected_inputs` is permanent memory: an input a person rejected is never proposed again.
- Setting `explained` changes how the note is rewritten later. Rules then write only the sections the agent did not write.
- `Explained` keeps, for each file a writer read, the hash it had then. A submit of only some sections keeps the files of the sections it leaves alone, so `behind` can list a file straight after a submit.
- A line that is not valid JSON stops the whole load, so a bad merge in git must be fixed by hand.
- A line written by a newer CodeWiki that this version cannot read is skipped on load but blocks every change. The user sees a plain sentence to update CodeWiki; the parser's reason is only in the log (look for "cannot be read by this version of CodeWiki").
- Newer fields such as `gone`, `cited` and `tested` are optional on load, so an older line still reads.
- A gone note stays in the vault but is not counted by `live_notes`.

## See also

- [[_index]]
- [[cw-vault]]
