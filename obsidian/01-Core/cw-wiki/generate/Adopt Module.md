---
tags: [core, cw-wiki, module]
---

# Adopt Module

> Notes found in the vault that CodeWiki did not write.

## Source

- `crates/cw-wiki/src/generate/adopt.rs` — module `cw_wiki::generate::adopt`

## How it works

1. `Run::input_of` in [[cw-wiki]] and `keep_placed_pictures` in [[Generate Module]], and 6 more, call `read_optional`. `read_optional` calls `Error::io` in [[Error]].
2. `carry_moves` in [[Moves Module]] and `freeze_names` in [[Sync Module]], and 1 more, call `planned_path`. `planned_path` calls `sanitize_name` in [[Registry Module]].
3. `generate_with` in [[Generate Module]] calls `adopt_existing`. `adopt_existing` calls `list_notes`, then `NoteKind::from_file_name` in [[NoteKind]], then `Error::io` in [[Error]], then `Note::parse` in [[Note Module]], then `adopted_kind`, then `cited_sources`, and 1 more. `list_notes` calls `walk`. `adopted_kind` calls `NoteKind::from_file_name` in [[NoteKind]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn read_optional(path: &Path) -> Result<Option<String>>` — internal function, returns `Result<Option<String>>`; called by `Run::choose_leaving`, `Run::finish`, `Run::input_of`, `Run::judge_hand_notes` and 4 more.
- `fn list_notes(vault: &Path) -> Result<Vec<String>>` — Vault-relative paths of every Markdown note on disk.
- `fn adopted_kind(path: &str, note: &Note) -> NoteKind` — kind of a note that CodeWiki did not write, from its name and tags.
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
- [[Moves Module]] — from `carry_moves`, `follow_units`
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

## See also

- [[_index]]
- [[cw-wiki]]
