---
tags: [core, codelore-mcp, module]
---

# Format Module

> What the tools answer, in words: the text made of a backend's JSON answer.

## What it does

The backend answers the bridge in JSON, but an agent reads words. This module turns each JSON answer into the plain text a tool returns: project lists, contracts, impacted tests, sync reports, the queue of waiting notes, a note's brief, and the result of a submission. Keeping the wording here means the texts agents are told can be read and changed in one place.

## Source

- `crates/codelore-mcp/src/format.rs` — module `codelore_mcp::format`

## How it works

Two small helpers carry the rest: `field` gives a string under a key or an empty one, and `rows` gives an array's items or none. A missing key never fails, which also lets a newer bridge work with an older backend.

`sync_text` builds a one-paragraph report: notes written, kept, proposed, removed and adopted, lint warnings by rule, proposals applied at once when approve everything is on, notes that kept their explanation, and how many notes now wait. `waiting_line` counts the waiting notes. `waiting_text` lists them with the reason each waits, and says when other agents hold some. With a claim, it adds how long the notes are kept.

`brief_text` shows the note's path and `base`, a STOP line if a sync is needed first, a warning if the owner edited the note by hand, the sections to write, the files to read, and the limits. `outcome_text` maps a submission result (saved, issues, proposed, sync first, changed) to the next step the agent should take. `note_text` warns that a note describes code that is gone, and names which sections were left out. The contract, project, and impacted-test functions format their lists as lines.

## Items

- `pub(crate) fn open_text(entry: &Value, notes: Option<u64>, kept: bool) -> String` — what `open_project` tells the agent about a project in the list. In a `kept` session it names no tool to call next: every other one is refused.
- `pub(crate) fn close_text(closed: &Value) -> String` — what `close_project` tells the agent when it removed, or found nothing to remove.
- `pub(crate) fn field<'a>(value: &'a Value, key: &str) -> &'a str` — the string under `key`, or an empty string.
- `pub(crate) fn rows<'a>(value: &'a Value, key: &str) -> Vec<&'a Value>` — internal function, returns `Vec<&'a Value>`; called by `Bridge::get_workspace`, `ClaimIds::hold`, `brief_text`, `outcome_text` and 5 more.
- `pub(crate) fn repo_contracts_text(found: &Value) -> String` — text for the contracts of one repository.
- `pub(crate) fn workspace_contracts_text(all: &Value) -> String` — text for contracts matched across the workspace.
- `pub(crate) fn impacted_file_text(file: &Value) -> String` — one test file of `get_impacted_tests`: where it is, what it runs and, when a suite note covers it, that note.
- `pub(crate) fn waiting_line(waiting: &Value) -> String` — how many notes wait for an agent, in words; empty when none does.
- `pub(crate) fn sync_text(report: &Value) -> String` — what a sync did, and what it left for an agent.
- `pub(crate) fn waiting_text(queue: &Value, claimed: bool) -> String` — the queue of notes that wait, for an agent to read. `claimed` tells that the listing asked to keep the notes for this agent.
- `pub(crate) fn brief_text(brief: &Value) -> String` — the brief of one note, for an agent to read.
- `pub(crate) fn outcome_text(outcome: &Value) -> String` — what became of a submission, for an agent to act on.
- `pub(crate) fn note_text(content: &Value) -> String` — the text of a note as the backend answered, with a last line that names what was left out and how to get it.

## Depends on

- [[cl-core]] — uses `CLAIM_MINUTES`, `VAULT_DIR`

## Used by

- [[codelore-mcp]] — from `close_project`, `decide_proposal`, `get_contracts`, `get_impacted_tests`
- [[Review Module (tools)]] — from `held_text`, `proposal_subject`, `proposal_text`, `proposals_text`
- [[ClaimIds]] — from `hold`, `settle`
- [[Projects Module]] — from `close_listed`
- [[Bridge]] — from `call`

## Tested by

- `crates/codelore-mcp/src/tests/texts.rs`

```sh
cargo test -p codelore-mcp tests::texts::
```

## What the tests protect

The tests hold the words an agent acts on. A brief shows the `base` value, the agent's own sections, the files to read and the limits, and it warns when a sync is needed or the owner edited the note. Each answer to a submission names the next step: fix the faults, sync, get the brief again, or nothing more.

A sync report counts what waits for an agent and keeps notes edited by hand apart from that queue. Notes that lack only their tests section are counted and worded apart. A report from an older backend, with fields missing, still reads well. Claimed notes are announced as kept, and a queue that other agents hold is not called empty of fitting notes.

A cut note names what was left out, and a note about gone code says so first. The contract and impacted-test lines are checked too. The texts for opening and closing a project are checked through the project tools.

Unprotected: the limits on long lists (matched calls, tests per file), most reasons a note is kept after its code went (only the history one is checked), and an unknown outcome.

## Gotchas

- Agents act on exact phrases here, for example the STOP line, or Call get_note_brief again. Reword with care.
- `workspace_contracts_text` shows at most 80 matched calls, `impacted_file_text` at most 12 tests per file. The rest is only counted.
- An older backend may omit counters such as lint rules or the incomplete count. They default to nothing, and the lines are left out.

## See also

- [[_index]]
- [[codelore-mcp]]
