---
tags: [core, cw-server, module]
---

# Notes Module (api)

> Notes and the explanations that wait for a writer.

## Source

- `crates/cw-server/src/api/notes.rs` — module `cw_server::api::notes`

## How it works

What the functions of this module call:

1. `repo_status` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `status` in [[Query Module]].
2. `repo_overview` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `overview` in [[Query Module]].
3. `list_notes` calls `blocking` in [[Api Module]], then `list_notes` in [[Query Module]], then `Repo::open` in [[Repo (api)]].
4. `read_note` calls `blocking` in [[Api Module]], then `Error::invalid` in [[Error]], then `read_note_as` in [[Query Module]], then `Repo::open` in [[Repo (api)]].
5. `write_note` calls `blocking` in [[Api Module]], then `Repo::open` in [[Repo (api)]], then `write_note` in [[Query Module]], then `index_notes` in [[Service Module]].

3 more entry points: `list_explanations`, `read_explanation`, `write_explanation`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `repo_status` — internal function, returns `Api<cw_wiki::query::Status>`; called by `routes`.
- `repo_overview` — internal function, returns `Api<cw_wiki::query::Overview>`; called by `routes`.
- `list_notes` — internal function, returns `Api<Vec<cw_wiki::query::NoteInfo>>`; called by `routes`.
- `pub(super) struct NoteQuery` — internal struct; used by `read_explanation`, `write_note`.
- `pub(super) struct NoteReadQuery` — what a read of a note asks for. A write names the note alone.
- `read_note` — internal function, returns `Api<cw_wiki::query::NoteContent>`; called by `routes`.
- `pub(super) struct NoteBody` — internal struct; used by `write_note`.
- `write_note` — internal function, returns `Api<Value>`; called by `routes`.
- `pub(super) struct ExplanationsQuery` — which waiting notes a coding agent asks for.
- `const MAX_AGENT_LEN: usize` — the longest agent id accepted.
- `list_explanations` — the notes that wait for a coding agent to explain them.
- `read_explanation` — what a coding agent needs to explain one note.
- `pub(super) struct WriteExplanationQuery` — which note an agent writes, and who it is.
- `write_explanation` — take what a coding agent wrote for one note. Every outcome is an answer with status 200, also the one that lists faults: a client keeps the body of an answer and only one line of an error, and the agent must read each fault to fix it.

## Depends on

- [[Query Module]] — uses `NoteContent`, `NoteInfo`, `Overview`, `Status`
- [[Explanations Module]] — uses `Brief`, `Outcome`, `Queue`, `Scope`
- [[Claims]] — uses `claim`, `expire`, `others`, `release`
- [[Api Module]] — uses `Api`, `blocking`, `lock_claims`
- [[Repo (api)]] — uses `index`, `open`
- [[Repos Module (api)]] — uses `approve_everything`
- [[Service Module]] — uses `index_notes`
- [[Error]] — uses `invalid`

## Used by

- [[Api Module]] — from `routes`

## Tested by

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## See also

- [[_index]]
- [[cw-server]]
