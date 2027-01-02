---
tags: [core, cl-vault]
---

# NoteEntry

> One record in the vault's bookkeeping: everything CodeLore remembers about a single note.

## What it does

One record in the vault's bookkeeping: everything CodeLore remembers about a single note. Notes themselves carry only tags, so this record holds the note's id, path and kind, where it came from, which source files it cites, the hashes that tell whether it changed, and what an agent explained.

## Source

- `crates/cl-vault/src/manifest.rs` — definition of `NoteEntry`

## How it works

[[VaultMeta]] keeps entries in a map keyed by note id and writes them as one JSON line each. [[Lifecycle Module]] reads an entry to decide what may be done to the note.

- `body_hash` is the hash of the text as CodeLore last wrote or adopted it. A file whose hash differs was edited by a person.
- `input_hash` is the hash of everything that fed the last generation. If new inputs hash the same, nothing is rewritten.
- `sources` lists the cited files as [[SourceRef]] items with the hash seen at that time. A different hash now means the note is stale.
- `explained` is set once an agent explained the note. After that, rules write only their own sections. It records the files the explanation was written from, with their hashes.
- `behind` holds one line per reason the explanation may be behind the code. A sync rewrites it, and so does a submit, by the same rule. A partial submit can leave lines in it.
- `model` names the agent that explained the note, and `illustration` points to the file that keeps its pictures.
- `rejected_inputs` lists inputs for which a person rejected a proposal.
- `cited` lists the repository paths a note that CodeLore did not write names.
- `gone` is set while the note stays although what it describes is gone, see [[Gone]].
- `tested` is set at every sync: whether a test reaches the note's code. It decides whether the note has `What the tests protect`.
- `test_sources` lists the test files that `Tested by` named at the last sync.

A submit fills `explained`, `model`, `illustration`, `body_hash` and `behind` in one step. Approving an agent's proposal for a hand-edited note keeps the owner's `body_hash`, so the note stays the owner's.

## Items

Declared as `pub struct NoteEntry`.

## Depends on

- [[Manifest Module]] — uses `Explained`, `Origin`
- [[Gone]] — uses `Gone`
- [[SourceRef]] — uses `SourceRef`
- [[NoteKind]] — uses `NoteKind`

## Used by

- [[Explanations Module]] — from `agent_sections`, `all_waiting`, `changed_since_sync`, `count`
- [[VaultMeta]] — from `VaultMeta`, `by_path`, `load`, `notes_for_source`
- [[cl-wiki]] — from `apply_action`, `propose_change`, `update_behind`
- [[Generate Module]] — from `fresh_entry`, `keep_placed_pictures`, `weave_kept`
- [[Query Module]] — from `find_entry`, `info`, `title_of`
- [[Lifecycle Module]] — from `action`, `state`
- [[Edit Module]] — from `choose_note`, `cites_symbols_only`
- [[Own Project Tests Module]] — from `ids`, `note`

## Tested by

11 tests inline in `crates/cl-vault/src/manifest.rs`.

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/proposals.rs`, `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-wiki]] — `crates/cl-wiki/tests/briefing.rs`
- [[Tests of cl-wiki (explanations.rs)]] — `crates/cl-wiki/tests/explanations/crlf_and_pictures.rs`, `crates/cl-wiki/tests/explanations/opening.rs`, `crates/cl-wiki/tests/explanations/queue.rs`, `crates/cl-wiki/tests/explanations/submit.rs`, `crates/cl-wiki/tests/explanations/tests_section.rs`
- and 9 more

```sh
cargo test -p cl-vault --lib manifest::
cargo test -p cl-server --test api
cargo test -p cl-wiki --test briefing
cargo test -p cl-wiki --test explanations
```

## What the tests protect

Inline tests save entries and load them back equal, and check that `tested` is written only when it is set. They also check that an older line loads and that a gone note keeps its reason across a save. A line whose kind this version does not know is not turned into an entry: it is left out of the loaded notes, and the wiki cannot be changed until CodeLore is updated.

The wiki and API tests use entries through real syncs, briefs, submits and answers. They prove that `explained`, `model`, `illustration` and `behind` are set and cleared at the right moments:

- A submit records who explained the note and from which files; a changed file puts it behind, and naming the file in `read` clears that.
- A section sent alone keeps what the other sections were written from.
- A file with CRLF line endings, or a hash of raw bytes from an older version, does not put a note behind.
- A submit whose record cannot be saved puts the note back as it was.
- A note its owner edited gets a proposal, and approving it keeps the owner's `body_hash`.
- An input recorded in `rejected_inputs` is not proposed again.
- A test file that starts to reach a note makes it wait as incomplete, through `tested`.
- `gone` is checked through the retire and move cases.

Unprotected: the `commit` field of an entry.

## Gotchas

- Optional fields are left out of the JSON when empty, so the file stays short and diffs stay small. An older line without `cited` or `gone` still loads.
- `path` is relative to the vault, not to the repository.
- `origin` `Adopted` means the note existed before CodeLore managed the vault. It is treated as human-owned from the start.
- Changing the `body_hash` by hand makes CodeLore think the note was edited.
- A note with `gone` set is not counted as part of the wiki.

## See also

- [[_index]]
- [[Manifest Module]]
