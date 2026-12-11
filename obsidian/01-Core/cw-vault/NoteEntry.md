---
tags: [core, cw-vault]
---

# NoteEntry

> `NoteEntry` struct defined in `cw_vault::manifest`.

## What it does

One record in the vault's bookkeeping: everything CodeWiki remembers about a single note. Notes themselves carry only tags, so this record holds the note's id, path and kind, where it came from, which source files it cites, the hashes that tell whether it changed, and what an agent explained.

## Source

- `crates/cw-vault/src/manifest.rs` — definition of `NoteEntry`

## How it works

[[VaultMeta]] keeps entries in a map keyed by note id and writes them as one JSON line each. [[Lifecycle Module]] reads an entry to decide what may be done to the note.

- `body_hash` is the hash of the text as CodeWiki last wrote or adopted it. A file whose hash differs was edited by a person.
- `input_hash` is the hash of everything that fed the last generation. If new inputs hash the same, nothing is rewritten.
- `sources` lists the cited files as [[SourceRef]] items with the hash seen at that time. A different hash now means the note is stale.
- `explained` is set once an agent explained the note. After that, rules write only their own sections. It records the files the explanation was written from, with their hashes.
- `behind` holds one line per reason the explanation may be behind the code. A sync rewrites it, and so does a submit, by the same rule. Sections a submit leaves alone stay tied to the files their writer read, so a partial submit can leave lines in `behind` until those sections are sent again or the changed files are named in `read`.
- `model` names the agent that explained the note, and `illustration` points to the file that keeps its pictures.
- `rejected_inputs` lists inputs for which a person rejected a proposal.
- `cited` lists the repository paths a note that CodeWiki did not write names.
- `gone` is set while the note stays although what it describes is gone from the repository, see [[Gone]].
- `tested` is set at every sync: whether a test reaches the note's code. It decides whether the note has `What the tests protect`.
- `test_sources` lists the test files that `Tested by` named at the last sync.

## Items

Declared as `pub struct NoteEntry`.

## Depends on

- [[Manifest Module]] — uses `Explained`, `Origin`
- [[Gone]] — uses `Gone`
- [[SourceRef]] — uses `SourceRef`
- [[NoteKind]] — uses `NoteKind`

## Used by

- [[Explanations Module]] — from `agent_sections`, `all_waiting`, `changed_since_sync`, `count`
- [[cw-wiki]] — from `apply_action`, `entry`, `entry_by_id`, `entry_of`
- [[VaultMeta]] — from `VaultMeta`, `by_path`, `load`, `notes_for_source`
- [[Generate Module]] — from `fresh_entry`, `keep_placed_pictures`, `weave_kept`
- [[Query Module]] — from `find_entry`, `info`, `title_of`
- [[Lifecycle Module]] — from `action`, `state`
- [[Edit Module]] — from `choose_note`, `cites_symbols_only`
- [[Own Project Tests Module]] — from `ids`, `note`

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

Inline tests save entries and load them back equal, and check that `tested` is written only when it is set, so an entry for untested code has no extra field. They also check that an older line loads and that a gone note keeps its reason across a save.

The tests of [[Tests of cw-wiki (pipeline.rs)]], [[Tests of cw-wiki]] and [[Tests of cw-server (api.rs)]] use entries through real syncs, briefs, submits and API answers. They prove that `explained`, `behind`, `gone`, `tested` and `test_sources` are set and cleared at the right moments, for example that a test file which starts to reach a note puts a written tests section behind, and that a section sent alone keeps what the other sections were written from.

Unprotected: `rejected_inputs`, `cited`, `illustration` and `model` as fields on their own, and a hand-edited `body_hash`.

## Gotchas

- Optional fields are left out of the JSON when empty, so the file stays short and diffs stay small. An older line without `cited` or `gone` still loads.
- `path` is relative to the vault, not to the repository.
- `origin` `Adopted` means the note existed before CodeWiki. It is treated as human-owned from the start.
- Changing the `body_hash` by hand makes CodeWiki think the note was edited.
- A note with `gone` set is not rewritten by the updater and is not counted as part of the wiki.

## See also

- [[_index]]
- [[Manifest Module]]
