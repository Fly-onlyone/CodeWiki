---
tags: [core, cw-server]
---

# Phase

> `Phase` enum defined in `cw_server::embed_job` with 1 methods.

## What it does

`Phase` is the state of the background embedding job: `Embedding` while it works, then one of `Done`, `Failed` or `Cancelled`. It is sent to clients as a lowercase word in the job record and in the status line the tray reads.

## Source

- `crates/cw-server/src/embed_job.rs` — definition of `Phase`

## How it works

`Jobs::begin` starts a job in `Embedding`. When `run` finishes, it sets `Done` if all repositories were handled, `Cancelled` if the job was stopped by a client, and `Failed` with an error text if the embedder failed. `Phase::over` is true for the three final phases. `Jobs::begin` uses it to allow a new job only after the last one is over, `running` uses it to tell whether a job is active, and `status` reports only unfinished jobs.

## Items

Declared as `pub(crate) enum Phase`.

Members:

- `fn over(self) -> bool` — private method, returns `bool`.

## Used by

- [[Jobs (cw-server)]] — from `begin`, `running`, `status`
- [[Job (cw-server)]] — from `Job`

## Tested by

- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test embed_job
```

## What the tests protect

The embed job tests check the phases a client sees: a job that is running blocks a second one, cancel ends it, and a failed embedder leaves a failed job that can be restarted. They do not test `over` alone. The `Done` result for a backend with semantic search switched off is only covered through the whole job.

## Gotchas

- When the backend is closing, `run` returns without changing the phase, so a job can stay in `Embedding` in memory as the process ends.
- A cancelled job keeps the vectors it already stored.

## See also

- [[_index]]
- [[Embed Job Module]]
