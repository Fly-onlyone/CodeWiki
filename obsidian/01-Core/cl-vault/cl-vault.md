---
tags: [core, cl-vault]
---

# cl-vault

> Obsidian vault model for CodeLore: notes, manifest, name registry, linter, lifecycle and proposals.

## What it does

The model of an Obsidian vault for CodeLore. It knows what a note is and how to read one, which sections each kind of note has, who wrote which part, which notes exist and what they are called, whether a note may be rewritten, and how changes to human-edited notes wait for review. It also records notes whose code is gone, and renames a vault's metadata folder from its old CodeWiki name. Other crates generate and serve notes; this one decides what is allowed and keeps the records.

## Source

- `crates/cl-vault/Cargo.toml` — package manifest
- `crates/cl-vault/src/lib.rs` — crate root

## How it works

The crate is a library with eight modules, all declared in its root. The root re-exports their main types and functions, so callers write `cl_vault::NoteEntry`, `cl_vault::Proposal` or `cl_vault::weave`. This includes `Retired`, `Inferred`, `Offer` and `Held` of the proposal queue, and `extract`, `unlink_dead` and `rename_links` of the explanation module.

1. [[Note Module]] parses a note into title, summary, sections and links, and defines [[NoteKind]].
2. [[Manifest Module]] stores the bookkeeping for every note, loaded as [[VaultMeta]]. The folder is `.codelore/`, or `.codewiki/` in a vault made before the rename.
3. [[Registry Module]] holds the unique note names and resolves links. It also keeps an index by note id, so that finding a note by id is one lookup. The index is rebuilt on load and is not part of the stored file.
4. [[Lint Module]] checks a note's style.
5. [[Lifecycle Module]] turns a note's state into an action: keep, regenerate, merge or propose.
6. [[Proposal Module]] stores proposals for notes a person edited, and retire proposals for notes whose code is gone. A reviewer can hold a pending proposal for a person, and a decided retire proposal records which of its notes stayed.
7. [[Explanation Module]] splits a note between the rules' sections and an agent's sections and weaves them back together. It also rewrites the links in an agent's text: a link to a removed note becomes plain words, and a link to a renamed note takes the new name.
8. [[Migrate Module]] backs the `codelore migrate-vault` command.

A typical update asks `state` and `action` about each note, writes or merges the note if allowed, runs the linter, and records the result in the manifest.

## Items

Modules:

- [[Explanation Module]] — who writes which part of a note, and how the two parts are put together.
- [[Lifecycle Module]] — note lifecycle: what may be done to a note given its state on disk.
- [[Lint Module]] — style linter for vault notes.
- [[Manifest Module]] — machine metadata stored in `obsidian/.codelore/`.
- [[Migrate Module]] — `codelore migrate-vault`: rename a vault's meta folder from the name it had under CodeWiki (`LEGACY_MANIFEST_DIR`) to `MANIFEST_DIR`.
- [[Note Module]] — parsing of a note's structure: frontmatter, title, summary, sections, links.
- [[Proposal Module]] — the review queue: proposed changes to human-edited notes.
- [[Registry Module]] — the note-name registry.

## Depends on

- [[Error Module]] — uses `Result`
- [[Error]] — uses `external`

## Tested by

77 tests inline in the crate's source files.

```sh
cargo test -p cl-vault
```

## What the tests protect

The tests sit inside each module and use temporary vault folders and small notes held in the test code. No network or model is needed.

- Notes: a note splits into sections and joins again, and parsing finds structure and links outside code.
- Manifest: metadata saves and loads equal, entries are sorted, an empty vault loads as default, older lines still load, an unknown kind blocks changes and a garbled line fails the load. A new vault gets `.codelore`; an old `.codewiki` is used in place. On Windows a save goes through while git holds a mapped view of the files.
- Registry: names, paths and maps resolve, a duplicate name is refused, titles are cleaned, and a lookup by id agrees with a scan, also after a round trip.
- Lint: a good note passes, banned constructs are caught outside code, and tolerant mode keeps a broken link an error.
- Lifecycle: every state and action is covered, and a human-edited note never gets `Regenerate`.
- Proposals: creating one does not touch the note, approving writes it, approval refuses when the note changed, only pending ones count, a newer one replaces the pending one, a retire proposal names every note and touches none, a hold and a decider are recorded, an identical resubmission keeps a hold, and ids with path traversal are refused.
- Explanation: weaving keeps the facts and the agent's text in their places.

The suites in [[Tests of cl-wiki (pipeline.rs)]] run these modules together through a real sync.

Unprotected: two writers using one vault at once, a manifest with another schema number, and a proposal file cut short by a crash: proposal files are written in place, not by rename, and no test checks that.

## Gotchas

- This crate does not generate note text or call a model. It only decides, parses, checks and records. Its normal dependencies are small: `cl-core`, `log`, `serde`, `serde_json` and `similar`, the last one for diffs of proposals. `log` carries the warning with the parser's reason when a newer wiki is refused.
- Rules and agents share one note, divided by section. A person who edits any part makes the whole note human-owned, and later changes go through the proposal queue.
- Metadata sits in plain sorted files so that git diffs stay small. Hand edits to them change how CodeLore sees a note.
- The metadata is saved by writing drafts and renaming them over the old files, never by cutting a file short, because git may hold a view of the file open on Windows. The test that proves it needs `windows-sys`, which the crate lists only as a Windows dev dependency: it does not build or run on other systems.
- A save and a load of a wiki written by a newer CodeLore differ: a load shows what it can read, but a save is refused while any line of `notes.jsonl` is unreadable. The refusal message is plain words for a banner and holds no parser error.
- A printed `Registry` shows the two maps only, not the index by id.

## See also

- [[_index]]
- [[Crate Dependency Flow]]
