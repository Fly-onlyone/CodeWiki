---
tags: [core, cl-server]
---

# Phase

> `Phase` is the state of the background embedding job: `Embedding` while it works, then one of `Done`, `Failed` or `Cancelled`.

## What it does

`Phase` is the state of the background embedding job: `Embedding` while it works, then one of `Done`, `Failed` or `Cancelled`. It is sent to clients as a lowercase word in the job record and in the status line the tray reads.

## Source

- `crates/cl-server/src/embed_job.rs` — definition of `Phase`

## How it works

`Jobs::begin` starts a job in `Embedding`. When `run` finishes, it sets `Done` if the work ended without a stop, which includes a job that found semantic search off, `Cancelled` if the job was stopped, and `Failed` with an error text if the embedder failed. `Phase::over` is true for the three final phases. `Jobs::begin` uses it to allow a new job only after the last one is over, `running` uses it to tell whether a job is active, and `status` reports only unfinished jobs.

## Items

Declared as `pub(crate) enum Phase`.

Members:

- `fn over(self) -> bool` — private method, returns `bool`.

## Used by

- [[Jobs (cl-server)]] — from `begin`, `running`, `status`
- [[Job (cl-server)]] — from `Job`

## Tested by

- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test embed_job
```

## What the tests protect

The embed job tests check the phases a client sees. A running job shows `embedding` and refuses a second one. A cancel ends it as `cancelled`. A finished update leaves a job in `done`. A failed embedder leaves a `failed` job that can be started again, and a successful embedder Test also gets such a job to `done`. A backend that starts with documents waiting tries once, and the failed job stays `failed` without a retry. The tests read the phase from the job route and do not test `over` alone.

Left unprotected: the `Done` result with a note for a backend whose semantic search is off, and the phase left as `Embedding` when the backend closes mid-job.

## Gotchas

- When the backend is closing, `run` returns without changing the phase, so a job can stay in `Embedding` in memory as the process ends.
- A cancelled job keeps the vectors it already stored.

## See also

- [[_index]]
- [[Embed Job Module]]
