---
tags: [core, cw-wiki, module]
---

# Adopt Module

> Notes found in the vault that CodeLore did not write.

## What it does

A vault is a folder of Markdown notes. Some notes in it were not written by CodeLore: a person wrote them, or an older run did. This module finds those notes on disk and registers them in the manifest (the vault's list of notes) as adopted, so a later run knows them and does not overwrite them. It also holds two small helpers that other generate modules share: `read_optional` and `planned_path`.

## Source

- `crates/cw-wiki/src/generate/adopt.rs` — module `cw_wiki::generate::adopt`

## How it works

`adopt_existing` is called once per run from `generate_with`. It builds three lookups: file hashes from the scan, the paths the manifest already knows (lowercased), and the file names already taken. Then it walks the vault with `list_notes`. That walk skips folders that start with a dot, `_Templates` and `_Attachments`, and returns sorted vault-relative paths.

For each path it skips `README.md` and anything the manifest knows. Wikilinks resolve by note title, so two notes cannot share a name. If a second note has a name that is already taken, it is not adopted. It goes into `report.skipped` and the run goes on. A note whose file name belongs to a special kind (home, index) is exempt from this check.

A note that passes is parsed and entered as `adopted:<path>`. `adopted_kind` picks its kind from the file name first, then from its tags: pattern, integration, decision, glossary, test-suite, ci-workflow, operations, flow. With no match it is a concept. `cited_sources` reads the backticked spans of its `## Source` section and keeps those that name a scanned repository file, once each, with the scan's hash.

`read_optional` turns a missing file into `None` and any other read error into an error. `planned_path` builds the vault path of a planned note from its folder and sanitized title; home and index notes get fixed names.

## Items

- `pub(super) fn read_optional(path: &Path) -> Result<Option<String>>` — internal function, returns `Result<Option<String>>`; called by `Places::rename`, `Run::choose_leaving`, `Run::finish`, `Run::input_of` and 4 more.
- `fn list_notes(vault: &Path) -> Result<Vec<String>>` — Vault-relative paths of every Markdown note on disk.
- `fn adopted_kind(path: &str, note: &Note) -> NoteKind` — kind of a note that CodeLore did not write, from its name and tags.
- `fn cited_sources(note: &Note, file_hashes: &HashMap<&str, &str>) -> Vec<SourceRef>` — source files named in a note's `## Source` section that exist in the repo.
- `adopt_existing` — register notes found on disk that the manifest does not know.
- `pub(super) fn planned_path(note: &Planned) -> String` — internal function, returns `String`; called by `carry_moves`, `freeze_names`, `reserve_paths`.

## Depends on

- [[Note Module]] — uses `Note`, `parse`
- [[NoteKind]] — uses `NoteKind`, `from_file_name`
- [[Error Module]] — uses `Result`
- [[Manifest Module]] — uses `body_hash`
- [[Registry Module]] — uses `sanitize_name`
- [[Plan Module]] — uses `Planned`
- [[Workflows Module]] — uses `file_name`
- [[Error]] — uses `io`

## Used by

- [[Sync Module]] — from `choose_leaving`, `finish`, `freeze_names`, `judge_hand_notes`
- [[Generate Module]] — from `generate_with`, `keep_placed_pictures`
- [[Moves Module]] — from `carry_moves`, `rename`
- [[cw-wiki]] — from `input_of`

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

The pipeline suite has one test of adoption itself. A repository gets a hand-written home note and a hand-written note about `crates/engine/src/book.rs`, and a first run adopts both: it lists them as adopted, leaves their text exactly as it was, and raises no proposal. The file the adopted note cites gets no generated module or type note. The generated notes for the rest of the code link to the adopted note by its name. The manifest records both as adopted, with the cited file recorded as a source of the book note. When the code and the crate description change later, the home note's new text arrives as a proposal and the note is not overwritten.

The other pipeline tests, the health test and the agent-docs test run `adopt_existing` on every sync but start from a vault CodeLore wrote itself, so they adopt nothing. The health test is the exception: it writes a hand-made pattern note with a `## Source` list into the vault and generates again, then reads the drift report for that note. The moves and gone tests reach this module too: `planned_path` and `read_optional` run on every sync, and a hand-edited note that follows a moved file or stays after its subject is deleted is a note the manifest holds, though these tests assert on moves and retirement, not on adoption.

Unprotected: the tag-to-kind mapping in `adopted_kind`, which folders `list_notes` skips, the skip of a second note with a name that is taken, and the pairing of backtick spans in `cited_sources`. A change to any of these could pass without a test noticing.

## Gotchas

- A duplicate name is skipped, not adopted. It is only reported, so a hand-written note can stay unmanaged without an error.
- `README.md` at the vault root is never adopted.
- Adopted notes start with an empty `input_hash`. It is filled when a planned note is first matched to them.
- `cited_sources` reads every second backtick span of the `Source` section. A stray backtick in that section shifts the pairing.

## See also

- [[_index]]
- [[cw-wiki]]
