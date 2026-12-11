---
tags: [core, codewiki-mcp, module]
---

# Format Module

> What the tools answer, in words: the text made of a backend's JSON answer.

## Source

- `crates/codewiki-mcp/src/format.rs` — module `codewiki_mcp::format`

## How it works

1. `Bridge::get_workspace` and `Bridge::decide_proposal` in [[codewiki-mcp]], and 8 more, call `field`.
2. `Bridge::get_workspace` in [[codewiki-mcp]] and `proposal_subject` in [[Review Module (tools)]], and 2 more, call `rows`.
3. `Bridge::open_project` in [[codewiki-mcp]] calls `open_text`. `open_text` calls `field`.
4. `Bridge::close_project` in [[codewiki-mcp]] calls `close_text`. `close_text` calls `field`.
5. `Bridge::get_contracts` in [[codewiki-mcp]] calls `repo_contracts_text`. `repo_contracts_text` calls `rows`, then `field`.

7 more entry points: `workspace_contracts_text`, `impacted_file_text`, `sync_text`, `waiting_text`, `brief_text`, `outcome_text`, and 1 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(crate) fn open_text(entry: &Value, notes: Option<u64>) -> String` — what `open_project` tells the agent about a project in the list.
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

- [[cw-core]] — uses `CLAIM_MINUTES`, `VAULT_DIR`

## Used by

- [[codewiki-mcp]] — from `a_brief_tells_an_agent_what_is_its_own`, `a_cut_note_says_what_was_left_out`, `a_note_of_something_gone_says_so_first`, `a_sync_says_what_became_of_notes_of_code_that_is_gone`
- [[Review Module (tools)]] — from `held_text`, `proposal_subject`, `proposal_text`, `proposals_text`
- [[ClaimIds]] — from `hold`, `settle`
- [[Projects Module]] — from `close_listed`
- [[Bridge]] — from `call`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-mcp]]
