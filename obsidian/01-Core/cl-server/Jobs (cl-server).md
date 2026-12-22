---
tags: [core, cl-server]
---

# Jobs (cl-server)

> The job that runs, or the last one that ran.

## What it does

Holds the state of the one background embedding job: the one that runs, or the last that ran. A job computes search vectors for documents that still wait for one. The server allows only one job at a time. `Jobs` tracks its phase and progress so `GET /v1/embed/job` and `GET /v1/status` can report them, and it carries the flags that stop the job.

## Source

- `crates/cl-server/src/embed_job.rs` — definition of `Jobs`

## How it works

`Jobs` is created by `state` in [[cl-server]] through `default`. It holds the current `Job` behind a mutex, plus two flags, `cancel` and `closing`.

`start` calls `begin`, which refuses with an error when a job is still running, then clears the cancel flag and stores a fresh job in the `Embedding` phase. The work runs on a blocking task through `run` and `embed_all`.

`embed_all` goes over every repository that exists on disk, for up to three passes. A pass repeats only if a wiki update finished meanwhile. `embed_repo` skips a repository with no index, or one that is not behind. Otherwise it plans a run, embeds batch by batch, and stores each batch. At the end it plans once more, so a note saved during the run is embedded with its new text.

The write lock is held only for planning and storing, not while the embedder works. If an update finished in between, the run starts over from the index.

When the work ends, `run` sets the phase to `Done`, `Cancelled` or `Failed`. A failure keeps the error in the words a person reads (`user_message`). `status` gives a short value for the tray only while a job is not over; otherwise null. `cancel` and `close` set the flags, and the job stops at its next batch or its next repository. `close` also keeps `run` from setting a final phase.

## Items

Declared as `pub(crate) struct Jobs`.

Members:

- `fn default() -> Self` — public method, returns `Self`; called by `state`.
- `fn begin(&self, model: Option<String>) -> Result<Job>` — take the place of the running job, or say that one runs.
- `pub(crate) fn snapshot(&self) -> Option<Job>` — internal method, returns `Option<Job>`; called by `Jobs::status`.
- `pub(crate) fn cancel(&self)` — ask the running job to stop. What it stored stays.
- `pub(crate) fn close(&self)` — the backend stops: end the job at its next step.
- `pub(crate) fn status(&self) -> Value` — one line for `GET /v1/status`, where the tray reads it.

And 3 more private items with no comment.

## Depends on

- [[Error Module]] — uses `Result`
- [[Embed Job Module]] — uses `lock`
- [[Error]] — uses `invalid`
- [[Job (cl-server)]] — uses `Job`
- [[Phase]] — uses `over`

## Used by

- [[cl-server]] — from `call`, `call_named`, `hook`, `serve`
- [[Api Module]] — from `backend_status`, `call`, `log_request`, `the_outer_layer_sees_the_route_of_a_nested_request`
- [[Embed Job Module]] — from `after_update`, `embed_all`, `embed_repo`, `run`
- [[Settings Module (api)]] — from `cancel_embed_job`, `read_embed_job`
- [[Inner]] — from `Inner`

## Tested by

- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test embed_job
```

## What the tests protect

The job tests in `crates/cl-server/tests/embed_job.rs` drive the whole background job in-process, through the routes, with stand-in embedders. No model server is called, so they run on every platform. A gate holds a job inside its first batch so a test can look at it while it runs.

What they hold in place:

- Only one job runs at a time. A second start while one runs is refused with "another embedding job is running".
- A cancel stops the job at its next batch. What it already stored stays, and the next job embeds only the rest. A job with nothing to do ends as done with no documents.
- A note saved while a job runs ends with the vector of its new text.
- A failing embedder ends the job as failed with the reason, leaves the work to do, and a new start tries again.
- After a successful embedder test, a failed job runs again and ends done.
- A backend that starts with documents waiting tries exactly once, and nothing retries by itself afterwards.
- The status route shows a job to the tray only while it is not over.
- A backend that listens beyond this machine answers no job route.

Left unprotected: the three-pass repeat when an update finishes meanwhile, a repository skipped because its index cannot be read, the `closing` flag ending a job at shutdown, and semantic search switched off.

## Gotchas

- An index that cannot be read or written skips that repository and goes on. The reason lands in `skipped`. A failing embedder ends the whole job, since it would fail for the next repository too.
- Nothing retries by itself. A failed job stays failed until the next update or a manual reembed.
- Nothing is kept on disk. On start, `resume` looks at the indexes and starts a job if documents wait.
- When the backend is closing, `run` returns without setting a final phase.
- With semantic search off, the job ends as `Done` with a note, and does no work.
- `cancel` does nothing when no job runs. What the job already stored stays.

## See also

- [[_index]]
- [[Embed Job Module]]
