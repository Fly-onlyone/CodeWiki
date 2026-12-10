---
tags: [core, cw-wiki, module]
---

# Generate Module

> The generation pipeline: scan, plan, freeze names, render, lint, write.

## What it does

This is the engine that turns scanned code into a vault of notes. It runs the same steps for a first generation, an update after code changes, and a vault that already holds hand-written notes. For each note it decides whether to write it, merge new facts into it, propose a change, or leave it alone. It tracks which notes an agent explained that may now be behind the code. It also handles notes whose subject moved or is gone: it carries them to the new place, keeps them, or proposes to retire them. It returns a `Report` that says what happened.

## Source

- `crates/cw-wiki/src/generate.rs` — module `cw_wiki::generate`

## How it works

`generate_with` does these steps in order.

- Load the manifest. `adopt_existing` registers Markdown notes on disk the manifest does not know, with their kind from file name or tags (a `test-suite` tag gives a suite note, a `ci-workflow` tag a workflow note).
- Ask the plan module which notes should exist. Files covered by adopted notes get no new notes.
- Follow subjects. `carry_moves` gives a note whose type, module or pattern moved to the new planned note. It takes the new file name only if no other note has that name, compared without case; otherwise it keeps its own name. `follow_units` moves notes into the folder of a renamed unit.
- Freeze names: existing notes keep their paths, new notes get a free name from the registry.
- Judge hand-written notes with `gone::cited` and `gone::dangling`. Gone notes are queued in one retire proposal. A run deletes none.
- Render every draft and lint it in strict mode. Any lint error aborts the run.
- For each planned note, hash the draft with the template version. A new note is written. A known note goes through `lifecycle::state` and `lifecycle::action`: keep, merge, propose or regenerate. A merge keeps the agent's sections and pictures, except that a note no test reaches loses `What the tests protect`.
- Each note records whether a test reaches it and which test files it lists. Those test files count as sources of the explanation.
- Then the behind check: each file an explanation was written from is hashed again, and a changed or missing one puts a line in `NoteEntry::behind`. A note with a tests section also gets the reason "now tests this code" for a test file listed since.
- `explanations::waits` sorts the notes into `Report::behind`, `Report::behind_edited` and `Report::incomplete`.
- Notes CodeWiki wrote whose subject is gone are removed, or kept and marked `gone`.

## Items

- `pub const TEMPLATE_VERSION: u32` — bump when rendering changes in a way that should refresh every note.
- [[Report]] — struct
- `pub struct LintRuleCount` — what one lint rule warned about in a run.
- `fn some_of(paths: &[String]) -> String` — the first few of `paths`, and how many more there are.
- `fn notes(count: usize) -> String` — `1 note` or `3 notes`.
- `pub struct KeptGone` — A note a sync left in the vault although its subject is gone.
- `pub struct Moved` — A note that a sync moved because its subject moved.
- `fn list_notes(vault: &Path) -> Result<Vec<String>>` — Vault-relative paths of every Markdown note on disk.
- `fn adopted_kind(path: &str, note: &Note) -> NoteKind` — kind of a note that CodeWiki did not write, from its name and tags.
- `fn cited_sources(note: &Note, file_hashes: &HashMap<&str, &str>) -> Vec<SourceRef>` — source files named in a note's `## Source` section that exist in the repo.
- `adopt_existing` — register notes found on disk that the manifest does not know.
- `generate` — generate or update the vault of the repository at `root`, reading nothing but the repository: a package from outside it is described only by what an earlier run kept in the vault.
- `generate_with` — `generate`, with `packages` to say what a package from outside the repository is.
- `fn file_bytes(root: &Path, path: &str) -> Option<Vec<u8>>` — the bytes of the repository file `path`; nothing for a file that is gone or leaves the repository.
- `changed_sources` — the files an explanation was written from that read otherwise now, as one line of `NoteEntry::behind` each. `known` holds the hashes a scan just made; a file it lacks is hashed from disk. A sync and a submission both decide by this, so that the queue, the counts and the next sync agree.
- `pub(crate) const CHANGED: &str` — how a line of `NoteEntry::behind` ends that names a file that reads otherwise.
- `pub(crate) const GONE: &str` — how a line of `NoteEntry::behind` ends that names a file that is gone.
- `pub(crate) fn file_hash(root: &Path, path: &str) -> Option<String>` — the hash of the repository file `path` as it is now, made as a scan makes it; nothing for a file that is gone or leaves the repository.
- `pub(crate) fn hash_holds(root: &Path, path: &str, hash: &str) -> bool` — whether the repository file `path` is as it was when the vault recorded `hash` for it. A hash recorded before a scan read CRLF as LF is of the file's raw bytes: it holds while those bytes stay the same, or every file with CRLF line endings would read as changed.
- `struct Links<'a>` — which links of a note lead to a note once this run is over.

And 15 more items.

## Depends on

- [[Gone Module]] — uses `Left`, `UNLINKED`, `after_removal`, `cited`
- [[Proposal Module]] — uses `Retired`, `create`, `create_retire`, `list`
- [[VaultMeta]] — uses `VaultMeta`, `live_notes`, `load_for_change`, `registry`
- [[Explanation Module]] — uses `Woven`, `extract`, `unlink_dead`, `weave`
- [[Note Module]] — uses `Note`, `TESTS_SECTION`, `parse`, `split`
- [[NoteKind]] — uses `NoteKind`, `agent_sections`, `explainable`, `from_file_name`
- [[Git]] — uses `Git`, `holds`, `moves`, `new`
- [[cw-illustrate]] — uses `file_for`, `parse_pictures`, `serialize_pictures`

## Used by

- [[cw-wiki]] — from `a_moved_note_keeps_a_name_that_is_unique_in_the_vault`, `a_second_sync_of_a_tested_repository_writes_nothing`, `an_explained_python_module_survives_the_change_of_its_module_path`, `an_explanation_follows_its_subject_to_a_new_place`
- [[Explanations Module]] — from `brief`, `changed_files`, `changed_since_sync`, `gone_files`
- [[Report]] — from `Report`, `summarize`
- [[Service Module]] — from `run_update`

## Tested by

3 tests inline in `crates/cw-wiki/src/generate.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/explanations.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`

```sh
cargo test -p cw-wiki --lib generate::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test explanations
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The suites that list this module run the whole generator against temporary repositories, so they hold the engine's promises end to end:

- A first run writes every planned note, and a second run of an unchanged repository writes nothing.
- A hand-edited note is merged or proposed, never overwritten, and a run never deletes a hand-written note.
- An explanation survives a sync, follows its subject when the subject moves, and is marked behind only when a file it was written from changed or went. A moved note keeps a name that is unique in the vault.
- Notes that tests reach get their tests recorded, a tested repository's second sync writes nothing, and a note that lacks only the tests section is counted as incomplete rather than behind.
- CRLF files and raw byte hashes do not cause false changes.
- The workflow notes of a repository with CI are written and synced like any other note.

Left unprotected: no test aims at the rule that a style error in one draft stops the whole run, and the ways adoption, moves and gone notes interact are checked only for the cases the fixtures build. The skipping of folders such as `_Templates` when notes are adopted has no test of its own that I found.

## Gotchas

- A style error in any draft stops the whole run before any note is written.
- Raise `TEMPLATE_VERSION` when rendering changes and every note must refresh. It is part of every input hash.
- First contact with an adopted note only records its input hash and keeps it. Only later source changes raise a proposal.
- A run never deletes a hand-written note. It proposes, and a person decides.
- A change in the input that the note does not show queues no empty proposal. The input hash is recorded so the next run does not come back to it.
- A moved note keeps its old file name when the new one is taken, because two notes of one name would break link resolution.
- The sync report and the agents' queue count by one rule, `explanations::waits`. A behind note edited by hand is in `behind_edited`, not in `behind`.
- When the target of a moved subject is not clear, the note is listed in `possible_moves` and nothing is carried over.
- Two notes with the same name cannot both be managed. The second is skipped and listed in the report.
- Folders starting with a dot, `_Templates` and `_Attachments` are not adopted.
- A note no test reaches loses its tests section on the next sync, since the tests it described no longer reach it.
- Rules draw no pictures. A picture file of a note that no agent explained is deleted on every run.
- A hash taken from raw bytes holds only while those bytes stay the same. A sync renews it.

## See also

- [[_index]]
- [[cw-wiki]]
