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
- Follow subjects. `carry_moves` gives a note whose type, module or pattern moved to the new planned note, when git saw the move or one old and one new note share kind and name. The note takes the new file name only if no other note in the vault has that name (compared without case), since links resolve by name. Otherwise it keeps its own file name, in the new folder. `follow_units` moves notes into the folder of a renamed unit.
- Freeze names: existing notes keep their paths, new notes get a free name from the registry.
- Judge hand-written notes with `gone::cited` and `gone::dangling`. Gone notes are queued in one retire proposal. A run deletes none.
- Render every draft and lint it in strict mode. Any lint error aborts the run.
- For each planned note, hash the draft with the template version. A new note is written. A known note goes through `lifecycle::state` and `lifecycle::action`: keep, merge, propose or regenerate. A merge keeps the agent's sections and pictures. A propose builds its text the same way; if that equals the note as it stands, no proposal is queued, and the new input hash is recorded.
- Then the behind check: each file an explanation was written from is hashed again, and a changed or missing one puts a line in `NoteEntry::behind`.
- `explanations::waits` sorts the behind notes: a waiting note goes to `Report::behind`; an explained note its owner edited goes to `Report::behind_edited`.
- Notes CodeWiki wrote whose subject is gone are removed, or kept and marked `gone`.

## Items

- `pub const TEMPLATE_VERSION: u32` — bump when rendering changes in a way that should refresh every note.
- `pub struct Report` — public struct; used by `adopt_existing`, `carry_moves`, `follow_units`, `generate` and 6 more.
- `fn some_of(paths: &[String]) -> String` — the first few of `paths`, and how many more there are.
- `fn notes(count: usize) -> String` — `1 note` or `3 notes`.
- `pub struct KeptGone` — A note a sync left in the vault although its subject is gone.
- `pub struct Moved` — A note that a sync moved because its subject moved.
- `fn list_notes(vault: &Path) -> Result<Vec<String>>` — Vault-relative paths of every Markdown note on disk.
- `fn adopted_kind(path: &str, note: &Note) -> NoteKind` — kind of a note that CodeWiki did not write, from its name and tags.
- `fn cited_sources(note: &Note, file_hashes: &HashMap<&str, &str>) -> Vec<SourceRef>` — source files named in a note's `## Source` section that exist in the repo.
- `adopt_existing` — register notes found on disk that the manifest does not know.
- `fn unit_subfolder(path: &str) -> Option<&str>` — the folder a vault path is in, when it is below a unit of `01-Core`.
- `fn file_stem_lower(path: &str) -> String` — the name of the note at a vault path: its file name without `.md`, lowercased, as the registry compares names.
- `fn movable(id: &str) -> Option<(&str, &str)>` — what a note describes, for the kinds of subject that can move: the kind and the name alone, without the place. `type:engine::pricing::Price` gives `("type", "Price")`.
- `generate` — generate or update the vault of the repository at `root`, reading nothing but the repository: a package from outside it is described only by what an earlier run kept in the vault.
- `generate_with` — `generate`, with `packages` to say what a package from outside the repository is.
- `const CARRIED: &str` — how a line of `NoteEntry::behind` starts that says the note followed its subject to another place in the code.
- `fn file_bytes(root: &Path, path: &str) -> Option<Vec<u8>>` — the bytes of the repository file `path`; nothing for a file that is gone or leaves the repository.
- `pub(crate) fn file_hash(root: &Path, path: &str) -> Option<String>` — the hash of the repository file `path` as it is now, made as a scan makes it; nothing for a file that is gone or leaves the repository.
- `pub(crate) fn hash_holds(root: &Path, path: &str, hash: &str) -> bool` — whether the repository file `path` is as it was when the vault recorded `hash` for it. A hash recorded before a scan read CRLF as LF is of the file's raw bytes: it holds while those bytes stay the same, or every file with CRLF line endings would read as changed.
- `struct Links<'a>` — which links of a note lead to a note once this run is over.

And 9 more items.

## Depends on

- [[Gone Module]] — uses `Left`, `UNLINKED`, `after_removal`, `cited`
- [[Proposal Module]] — uses `Retired`, `create`, `create_retire`, `list`
- [[VaultMeta]] — uses `VaultMeta`, `live_notes`, `load`, `registry`
- [[Explanation Module]] — uses `Woven`, `extract`, `unlink_dead`, `weave`
- [[NoteKind]] — uses `NoteKind`, `agent_sections`, `explainable`, `from_file_name`
- [[Git]] — uses `Git`, `holds`, `moves`, `new`
- [[cw-illustrate]] — uses `file_for`, `parse_pictures`, `serialize_pictures`
- [[Note Module]] — uses `Note`, `parse`, `split`

## Used by

- [[cw-wiki]] — from `a_moved_note_keeps_a_name_that_is_unique_in_the_vault`, `an_explained_python_module_survives_the_change_of_its_module_path`, `an_explanation_follows_its_subject_to_a_new_place`, `an_integration_note_says_what_is_taken_and_at_which_version`
- [[Explanations Module]] — from `brief`, `changed_since_sync`, `submit`
- [[Service Module]] — from `run_update`, `update`, `update_in`
- [[Api Module]] — from `run_update`, `update_repo`
- [[codewiki]] — from `print_report`

## Gotchas

- A style error in any draft stops the whole run before any note is written.
- Raise `TEMPLATE_VERSION` when rendering changes and every note must refresh. It is part of every input hash.
- First contact with an adopted note only records its input hash and keeps it. Only later source changes raise a proposal.
- A run never deletes a hand-written note. It proposes, and a person decides.
- A change in the input that the note does not show (a list cut off at "And N more", a fact this kind does not print) queues no empty proposal. The input hash is recorded so the next run does not come back to it, and the owner's file and body hash stay.
- A moved note keeps its old file name when the new one is taken. Two notes of one name would break link resolution, so `carry_moves` checks every note's name, not only the ones in the same folder.
- The sync report and the agents' queue count by one rule, `explanations::waits`. A behind note edited by hand is in `behind_edited`, not in `behind`.
- When the target of a moved subject is not clear, the note is listed in `possible_moves` and nothing is carried over.
- Two notes with the same name cannot both be managed. The second is skipped and listed in the report.
- Folders starting with a dot, `_Templates` and `_Attachments` are not adopted.
- When the action is keep, the note's recorded sources are still refreshed to the current hashes.
- Rules draw no pictures. A picture file of a note that no agent explained is deleted on every run.
- A hash taken from raw bytes holds only while those bytes stay the same. A sync renews it.

## See also

- [[_index]]
- [[cw-wiki]]
