---
tags: [core, cl-server, module]
---

# Notes Module (api)

> Notes and the explanations that wait for a writer.

## What it does

This module holds the HTTP handlers for a repository's wiki notes and for the explanation queue. The app uses the first group to show status, overview and the note list, and to read and save a note. Coding agents use the second group to ask for notes that wait for an explanation, read a brief for one, and send back what they wrote. It also keeps two agents from being given the same note.

## Source

- `crates/cl-server/src/api/notes.rs` — module `cl_server::api::notes`

## How it works

Plain handlers open the repository with `Repo::open` and call `cl_wiki::query`. `list_notes` first calls `look_at_vault` on the repository, then reads the list. So no list a client holds is older than the watch on its vault: a vault written after that look moves `notes_rev` at the next status, even when no status was asked before.

`read_note` takes an optional `view`: none gives the whole note, `agent` gives the agent view, and any other value is an invalid request. `write_note` takes the write lock, saves the text, indexes that note and signals `notes_changed`.

The three explanation handlers first take a place in the gate (see [[Gate Module]]), and answer busy when none comes free in time. Only the app's own full list, `all=true`, takes no place.

`list_explanations` checks the `agent` id (1 to 64 characters) and refuses `all` together with `agent`. It builds a `Scope` from folder, files and limit. Under the claims lock it expires old claims, leaves out notes others hold, lists the queue and claims the listed notes for the agent. With `all` it drops the lock first, then lists every note, marks held ones and lends none.

`write_explanation` takes the writer's place, takes the write lock within the place's patience and calls `explanations::submit`. On a saved note it indexes that note only. On a proposed note it calls `approve_everything` and reports whether this proposal was approved. A saved or proposed note releases its claim and renews the agent's other claims.

## Items

- `repo_status` — internal function, returns `Api<cl_wiki::query::Status>`; called by `routes`.
- `repo_overview` — internal function, returns `Api<cl_wiki::query::Overview>`; called by `routes`.
- `list_notes` — internal function, returns `Api<Vec<cl_wiki::query::NoteInfo>>`; called by `routes`.
- `pub(super) struct NoteQuery` — internal struct; used by `read_explanation`, `write_note`.
- `pub(super) struct NoteReadQuery` — what a read of a note asks for. A write names the note alone.
- `read_note` — internal function, returns `Api<cl_wiki::query::NoteContent>`; called by `routes`.
- `pub(super) struct NoteBody` — internal struct; used by `write_note`.
- `write_note` — internal function, returns `Api<Value>`; called by `routes`.
- `pub(super) struct PlaceBody` — A folder of the wiki, and whether its code is behind the scenes.
- `place_folder` — keep a person's choice of which list a folder is shown in.
- `pub(super) struct ExplanationsQuery` — which waiting notes a coding agent asks for.
- `const MAX_AGENT_LEN: usize` — the longest agent id accepted.
- `list_explanations` — the notes that wait for a coding agent to explain them.
- `read_explanation` — what a coding agent needs to explain one note.
- `pub(super) struct WriteExplanationQuery` — which note an agent writes, and who it is.
- `write_explanation` — take what a coding agent wrote for one note. Every outcome is an answer with status 200, also the one that lists faults: a client keeps the body of an answer and only one line of an error, and the agent must read each fault to fix it.

## Depends on

- [[Query Module]] — uses `NoteContent`, `NoteInfo`, `Overview`, `Status`
- [[Explanations Module]] — uses `Brief`, `Outcome`, `Queue`, `Scope`
- [[Api Module]] — uses `Api`, `ApiError`, `blocking`, `lock_claims`
- [[Repo (api)]] — uses `index`, `open`
- [[cl-core]] — uses `VAULT_DIR`
- [[Repos Module (api)]] — uses `approve_everything`
- [[Backstage Module]] — uses `place`
- [[Service Module]] — uses `index_note`

## Used by

- [[Api Module]] — from `routes`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The API suite drives these routes end to end.

The repository tests hold in place the note reads: the whole note is the default, `view=agent` leaves out `How it works` and says so in `left_out`, any other view is a 400, a note can be read by its name, a path that climbs out of the vault is not found, and a note whose file is gone answers not found with a message that says it is gone. An edited note is proposed and approved, and a line from a newer version does not hide the other notes in the list.

The agents tests hold in place the explanation queue: the token is needed, the queue narrows by files, folder and limit, the brief names the sections that are the agent's, faults and a stale base come back as answers, a saved note shows in the note and in a search, and a changed source file puts the explanation behind. An edited note takes an agent's text as a proposal. Claims: two agents get different notes, the same agent keeps its own, `all=true` marks held notes, bad `agent` values are refused, a saved note frees its claim and moves `notes_rev`, and a submission with faults keeps its claim. A vault rewritten after `list_notes` read it moves `notes_rev`.

The proposals tests add that an agent's proposal waits in Ask and Auto mode and is approved at once, and reported so, in Approve everything mode.

A test beside the routes checks that a submission which cannot get the write lock is answered with status 429 and changes nothing.

Left unprotected: the renewal of an agent's other claims by a save, a save whose indexing fails, and a list or a brief refused as busy.

## Gotchas

- `write_explanation` answers with status 200 for every outcome, including a list of faults, because a client keeps the body of an answer but only one line of an error. A busy answer is the exception: it is status 429, and nothing was done.
- The claims lock is taken inside the write lock, never the other way, to avoid a deadlock. A gate place is taken before both.
- The app saves what it reads, so a read without `view` must always be the whole note.
- A proposal for a hand edited note is approved at once only when the review mode is Approve everything. In the other modes the answer says `approved` is not true and the proposal waits.
- A saved note frees its claim and moves `notes_rev` even if indexing it failed.
- `list_notes` looks at the manifest's file stamp on every call. The order matters: the look comes before the read of the list.

## See also

- [[_index]]
- [[cl-server]]
