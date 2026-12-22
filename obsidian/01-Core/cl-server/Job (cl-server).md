---
tags: [core, cl-server]
---

# Job (cl-server)

> A job as a page shows it.

## What it does

`Job` is the record of the background embedding job as the API shows it. A job computes search vectors for documents that still wait for one. `Job` tells a page which phase it is in, which embedder (`model`), which repository it is on and how many of the repositories, how many documents are done out of the total, which repositories it left out and why, a note, and an error if it failed.

## Source

- `crates/cl-server/src/embed_job.rs` — definition of `Job`

## How it works

`Jobs::begin` creates a `Job` in the `Embedding` phase, or refuses with an error when one still runs. The job code updates the record through `Jobs::change`: `embed_all` sets the repository name, its place among the repositories and their count, and `embed_repo` sets the document counts after each stored batch (and resets them when a run starts over). When the work ends, `run` sets the phase to `Done` or `Cancelled`, or sets `Failed` with the error in the words a person reads (`user_message`). `Jobs::snapshot` clones the record for `GET /v1/embed/job`, and `Jobs::status` gives a short line for `GET /v1/status` only while the job runs. A repository whose index cannot be read is added to `skipped` with its reason, and the job goes on.

## Items

Declared as `pub(crate) struct Job`.

## Depends on

- [[Phase]] — uses `Phase`

## Used by

- [[Jobs (cl-server)]] — from `Jobs`, `begin`, `change`, `snapshot`

## Tested by

- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test embed_job
```

## What the tests protect

The embed job tests drive the job through the HTTP routes with stand-in embedders. They hold in place that one job runs at a time, that cancel stops it, that an update leaves the rest to a job covering every repository, and that a failing embedder gives a failed job with a reason that can be started again. They also check that a backend which starts behind tries once, and that a note saved while the job is held gets the vector of its new text.

Several fields are checked: the phase, the model, the repository count and name, the documents done and total, the error, and an empty `skipped` list. The `note` field, the repository's place in the pass and a `skipped` list with entries, for repositories with unreadable indexes, are not pinned.

## Gotchas

- The record is kept only in memory. Nothing is saved on disk; a restarted backend looks at the indexes instead.
- A job in a finished phase stays visible until the next job replaces it.
- `note` is for what a person should know about a job that did not fail, such as semantic search being off.

## See also

- [[_index]]
- [[Embed Job Module]]
