---
tags: [core, cl-server, module]
---

# Embed Job Module

> The background embedding job: the one long job that may run.

## What it does

Semantic search needs a vector for each document. This module builds them in the background, so a wiki update does not wait for a slow model. One job at a time embeds every repository that still lacks vectors for the embedder in use. Three things start a job: the end of a wiki update, the start of the backend, and `POST /v1/embed/reembed`. Progress shows in `GET /v1/embed/job`.

## Source

- `crates/cl-server/src/embed_job.rs` — module `cl_server::embed_job`

## How it works

`start` asks the host for the embedder, takes the one place with `Jobs::begin` (which refuses with "another embedding job is running" while a job is not over) and spawns `run` on a blocking task. `run` calls `embed_all`, which makes up to `PASSES` passes over the registered repositories whose folder exists. With no embedder it ends at once as done, with a note that semantic search is off. `embed_repo` skips a repository that is not indexed or not behind. Otherwise it plans a `Run`, then loops: embed a batch with no lock held, take the write lock, and store the batch.

Each `after_update` raises the `updates` counter. If the counter moved while a batch was embedded, the batch is dropped and the run starts over from the index as it is now. A note saved meanwhile raises no counter, so at the end of a run `embed_repo` plans once more and embeds what is left, such as a note whose text changed. A new pass starts when updates ran meanwhile.

Failures split in two. An index that cannot be read puts that repository in `skipped` and the job goes on. A failing embedder ends the job as failed, because it would fail for the next repository too. The job's `error` is the person-readable `user_message` of that error, and the full text goes to the log.

`after_update` and `resume` start a job only when documents wait; `after_update` also only when none runs. `resume` runs at backend start and after a successful settings Test. Cancel and close only set flags: the job checks them between batches and between repositories, and a closing backend ends the job without a final phase.

## Items

- `const PASSES: usize` — how often a job looks over the repositories again when updates ran while it worked.
- [[Phase]] — enum
- [[Job (cl-server)]] — A job as a page shows it.
- [[Jobs (cl-server)]] — the job that runs, or the last one that ran.
- `fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T>` — private function, returns `MutexGuard<'_, T>`; called by `Jobs::begin`, `Jobs::change`, `Jobs::running`, `Jobs::snapshot` and 1 more.
- `pub(crate) fn start(state: &AppState) -> Result<Value>` — start a job in the background and answer with it as it starts. Must be called where the async runtime is known: a handler, or a blocking task of it.
- `enum End` — how a job's work ended when it did not fail.
- `fn run(state: &AppState, embedder: Option<Arc<dyn Embedder>>)` — private function; called by `embed_repo`, `start`.
- `enum Failure` — why a repository's embedding failed. An index that cannot be read or written is that repository's problem, and the job goes on with the next; an embedder that fails would fail for the next one too.
- `embed_repo` — embed one repository's documents. `Ok(false)`: the job was stopped.
- `fn embed_all(state: &AppState, embedder: Option<Arc<dyn Embedder>>) -> Result<End>` — embed the documents of every repository that waits, one after the other.
- `pub(crate) fn after_update(state: &AppState, root: &std::path::Path)` — what an update of a wiki leaves to do: count it, so that a run under way starts over, and embed in the background what the update left waiting.
- `pub(crate) fn resume(state: &AppState)` — at the backend's start, and after a Test that succeeds: go on with what waits, for any embedder. It tries once; a job that fails stays failed.

## Depends on

- [[Jobs (cl-server)]] — uses `begin`, `change`, `running`, `stopped`
- [[Repos Module]] — uses `RepoEntry`, `load`
- [[Service Module]] — uses `DOCUMENT_KINDS`, `open_existing_index_in`
- [[Error]] — uses `Error`, `user_message`
- [[Run]] — uses `is_done`, `plan`
- [[cl-index]] — uses `documents`
- [[Error Module]] — uses `Result`
- [[Semantic Module]] — uses `behind`

## Used by

- [[Jobs (cl-server)]] — from `begin`, `change`, `running`, `snapshot`
- [[cl-server]] — from `serve`
- [[Repos Module (api)]] — from `run_update`
- [[Settings Module (api)]] — from `reembed`
- [[Settings Module (cl-server)]] — from `test_embedder`

## Tested by

- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test embed_job
```

## What the tests protect

The test program `crates/cl-server/tests/embed_job.rs` is the only guard of the job. It drives the backend in the same process through its router, with stand-in embedders that are slow enough to watch, hold at a gate, fail, fail until a switch is flipped, or are off. None calls a model server, so the tests run on every platform. The program is a binary of its own because it sets the process's embedder, which the route tests must not see.

They hold in place:

- An update starts a job that embeds every repository, reports the model, the repository count and the documents done, ends with no error and an empty `skipped` list, and leaves nothing waiting. Once over, it is no longer shown in `/v1/status`.
- One job at a time: a second reembed is refused while one runs. Cancelling inside the first batch stores that batch and stops, the next job embeds only the rest, and a job with nothing to do finishes at once.
- A note written while the job is held gets the vector of its new text.
- A failing embedder ends the job as failed with a reason, leaves the documents waiting, and a new start tries again.
- A settings Test that succeeds starts the embedding again.
- A backend that starts behind tries once, shows why it failed, and does not retry by itself. `POST /v1/shutdown` still ends `serve`.
- A backend that listens beyond this machine answers no job route.

Left unprotected: the restart of a repository when an update lands during a batch, the extra pass for updates that ran meanwhile, a non-empty `skipped` list, a job that finds semantic search off, and closing the backend mid-job. The tests poll on real time, so a slow machine may time out.

## Gotchas

- Nothing is saved about a job. A restart looks at the indexes and goes on from there.
- Nothing retries a failed job. The next update, reembed or restart does.
- When the backend is closing, `run` returns without setting a final phase.
- With semantic search off, the job finishes at once with a note.
- Only the write step takes the write lock, so notes can be saved while a job runs.

## See also

- [[_index]]
- [[cl-server]]
