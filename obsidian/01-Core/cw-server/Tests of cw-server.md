---
tags: [core, cw-server, test-suite]
---

# Tests of cw-server

> Tests of the `cw-server` crate in `crates/cw-server/tests`: 1 file, 6 tests.

## What it protects

This suite guards the background embedding job of the backend. It checks that an update leaves the embedding of every repository to a job, that only one job runs at a time and cancel stops it, that a job whose embedder fails says why and can be started again, that a successful test of the embedder tries the embedding again, and that a backend which starts behind the code tries once. It also checks that a backend listening beyond this machine answers no job route. No test calls a real model server: the job gets stand-in embedders.

## Source

- `crates/cw-server/tests/embed_job.rs` — test file

## How it works

The tests drive the router in-process with real files in temporary folders. A stand-in embedder wraps the word-form embedder under another name, so the index counts as behind, and takes one text per batch, with a short pause so a test can watch the job between batches. A `Gate` holds a job inside its first batch until the test opens it; a guard opens it on drop, even when the test fails. A failing embedder counts its calls in a counter of its own per test. Helper `until` polls a condition up to a fixed number of tries. One test starts `cw_server::serve` for real and calls it over a socket.

Run one test alone by adding its name to the command in `Tests`.

## Tests

- `crates/cw-server/tests/embed_job.rs` — 6 tests: `a_backend_that_listens_beyond_this_machine_answers_no_job_route`, `an_update_leaves_the_rest_to_a_job_that_embeds_every_repository`, `one_job_runs_at_a_time_and_cancel_stops_it`, `a_job_whose_embedder_fails_says_why_and_can_be_started_again`, `a_test_that_succeeds_tries_the_embedding_again`, `a_backend_that_starts_behind_tries_once`. Run: `cargo test -p cw-server --test embed_job`.

## Protects

- [[Activity]]
- [[Activity Module]]
- [[Analysis Module (api)]]
- [[Api Module]]
- [[AppState]]
- [[Claims]]
- [[Claims Module]]
- [[Document]]
- [[Embed Job Module]]
- [[Embedder]]
- [[Error]]
- [[Error Module]]
- [[Host]]
- [[Inner]]
- [[Job (cw-server)]]
- [[Jobs (cw-server)]]
- [[LocalEmbedder]]
- [[Notes Module (api)]]
- [[OllamaEmbedder]]
- [[OpenAiEmbedder]]
- and 22 more

## Gotchas

- The suite is a test program of its own, because `serve` sets the process's embedder and inline budget, which the routes tested in the api suite must not see.
- Every harness must first call the helper that names the word-form embedder; otherwise an update may call whatever server the machine's environment names.
- The tests share process-wide statics (the gate, the counters and the switch of the server that comes up), so each static belongs to one test; reusing one in a second test would make them interfere.
- Waiting is by polling for about ten seconds, so a slow machine may time out and fail without a bug.
- The last test waits two full seconds on purpose, to prove that nothing retries by itself, so it is the slowest.

## See also

- [[_index]]
- [[cw-server]]
- [[Testing]]
