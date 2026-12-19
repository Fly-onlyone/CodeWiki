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

- Load the manifest. `adopt_existing` registers Markdown notes on disk the manifest does not know, with their kind from file name or tags.
- Ask the plan module which notes should exist. Files covered by adopted notes get no new notes.
- Follow subjects. `carry` gives a note whose type, module or pattern moved to the new planned note. It takes the new file name only if no other note has that name, compared without case. Notes also move into the folder of a renamed unit.
- Freeze names: existing notes keep their paths, new notes get a free name from the registry.
- Judge hand-written notes with `gone::cited` and `gone::dangling`. Gone notes are queued in one retire proposal. A run deletes none.
- Render every draft and lint it in strict mode. Any lint error aborts the run. Warnings do not; the `Report` counts them for each rule.
- For each planned note, hash the draft with the template version. A new note is written. A known note goes through `lifecycle::state` and `lifecycle::action`: keep, merge, propose or regenerate. A merge keeps the agent's sections and pictures, except that a note no test reaches loses `What the tests protect`.
- Each note records whether a test reaches it and which test files it lists. Those count as sources of the explanation.
- Behind check: each file an explanation was written from is hashed again, and a changed or missing one puts a line in `NoteEntry::behind`. A test file listed since adds "now tests this code".
- `explanations::waits` sorts the notes into `Report::behind`, `Report::behind_edited` and `Report::incomplete`.
- Notes CodeLore wrote whose subject is gone are removed, or kept and marked `gone`.

A lap timer runs through the function. It ends with one Info line: milliseconds spent to plan, name, render and write. `scripts/sync-scale.ps1` reads this line.

## Items

- `pub const TEMPLATE_VERSION: u32` — bump when rendering changes in a way that should refresh every note. 4: the notes name the product CodeLore, no longer CodeWiki.
- [[Report]] — struct
- `const LINT_NOTES_SHOWN: usize` — how many notes of a rule's warnings a report names.
- `pub struct LintRuleCount` — what one lint rule warned about in a run.
- `fn lint_breakdown(rules: BTreeMap<&'static str, (usize, Vec<String>)>) -> Vec<LintRuleCount>` — the warnings of `rules`, which hold each rule's count and the notes it warned about, one entry for a note however often it warned.
- `fn some_of(paths: &[String]) -> String` — the first few of `paths`, and how many more there are.
- `fn notes(count: usize) -> String` — `1 note` or `3 notes`.
- `pub struct KeptGone` — A note a sync left in the vault although its subject is gone.
- `pub struct Moved` — A note that a sync moved because its subject moved.
- `generate` — generate or update the vault of the repository at `root`, reading nothing but the repository: a package from outside it is described only by what an earlier run kept in the vault.
- `generate_with` — `generate`, with `packages` to say what a package from outside the repository is.
- `fn renamed_links(renames: &[(String, String)]) -> HashMap<String, String>` — the new link target of each note a rename of this run moved, for the links an agent wrote to it: by its old name and by its old path, both without `.md` and lowercased, as links name a note.
- `const MOVED: &str` — how a line of `NoteEntry::behind` starts that says a section of the agent's lost its place.
- `const CARRIED: &str` — how a line of `NoteEntry::behind` starts that says the note followed its subject to another place in the code.
- `fn write_note(path: &Path, text: &str) -> Result<()>` — private function, returns `Result<()>`; called by `Run::apply_action`, `Run::judge_hand_notes`, `Run::sync_note`, `keep_placed_pictures`.
- `fn write_readme(vault: &Path, repo_name: &str) -> Result<()>` — the vault's own README explains how to open it; written once, never updated.

Submodules: [[Adopt Module]], [[Moves Module]], [[Sources Module]], [[Sync Module]].

## Depends on

- [[Sync Module]] — uses `Run`, `apply_renames`, `carry`, `choose_leaving`
- [[Explanation Module]] — uses `Woven`, `extract`, `rename_links`, `unlink_dead`
- [[cw-illustrate]] — uses `file_for`, `parse_pictures`, `serialize_pictures`
- [[Plan Module]] — uses `Plan`, `Planned`, `plan`
- [[Note Module]] — uses `TESTS_SECTION`, `split`
- [[Adopt Module]] — uses `adopt_existing`, `read_optional`
- [[Sources Module]] — uses `changed_sources`, `file_hash`
- [[Manifests Module]] — uses `NoPackageInfo`, `PackageInfo`

## Used by

- [[cw-wiki]] — from `a_moved_note_keeps_a_name_that_is_unique_in_the_vault`, `a_moved_note_named_after_its_old_package_takes_the_new_name`, `a_note_an_older_sync_carried_takes_its_new_folders_name`, `a_second_sync_of_a_tested_repository_writes_nothing`
- [[Sync Module]] — from `choose_leaving`, `finish`, `judge_hand_notes`, `render_drafts`
- [[Moves Module]] — from `carry_moves`, `rename`
- [[Report]] — from `Report`, `summarize`
- [[Update Module (commands)]] — from `report_breaks_the_lint_warnings_down_one_line_a_rule`
- [[Service Module]] — from `run_update`

## Tested by

3 tests inline in `crates/cw-wiki/src/generate.rs`.

- [[Tests of cw-wiki]] — `crates/cw-wiki/tests/agentdocs.rs`, `crates/cw-wiki/tests/decisions.rs`, `crates/cw-wiki/tests/health.rs`
- [[Tests of cw-wiki (pipeline.rs)]] — `crates/cw-wiki/tests/pipeline.rs`, `crates/cw-wiki/tests/pipeline/explained.rs`, `crates/cw-wiki/tests/pipeline/js_python_units.rs`, `crates/cw-wiki/tests/pipeline/moves_and_gone.rs`, `crates/cw-wiki/tests/pipeline/test_suites.rs`

```sh
cargo test -p cw-wiki --lib generate::tests::
cargo test -p cw-wiki --test agentdocs
cargo test -p cw-wiki --test decisions
cargo test -p cw-wiki --test health
cargo test -p cw-wiki --test pipeline
```

## What the tests protect

The suites that list this module run the whole generator against temporary repositories, so they hold the engine's promises end to end:

- A first run writes every planned note, and a second run of an unchanged repository writes nothing, a tested one included. The same test pins `TEMPLATE_VERSION` at 4 in the manifest.
- A hand-edited note gets a proposal and is never overwritten. A rejected proposal is not made again.
- An explanation survives a sync, follows its subject when the subject moves, and is marked behind only when a file it was written from changed or went. A moved note keeps a name that is unique in the vault.
- A note nobody wrote in goes with its subject. Written work waits until git holds the deletion, and an explained note waits in a retire proposal; the next sync queues no second one.
- Notes that tests reach get their tests recorded; a listed file that stops reaching a note does not make it behind.
- CRLF files and raw byte hashes do not cause false changes: test facts are equal for both line endings.
- The report breaks lint warnings down by rule, and a report written before the breakdown still reads.
- The health tests generate a vault, then change the source and check that drift is reported against it.

Left unprotected: no test aims at the rule that a style error in one draft stops the whole run, and adoption, moves and gone notes interact only in the cases the fixtures build.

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
