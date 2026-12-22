---
tags: [core, cl-server]
---

# Host

> What the backend asks of the program it runs in: the embedder it embeds with.

## What it does

`Host` is the small set of hooks through which the backend reaches the program around it. Today it holds two function pointers: one that returns the embedder used for background embedding, and one that makes the embedder named by the settings the program's embedder. A real run uses `Host::default`. A test builds its own `Host`, so no model server is called and one test's settings do not leak into another.

## Source

- `crates/cl-server/src/lib.rs` — definition of `Host`

## How it works

`Host::default` points `embedder` at `cl_wiki::semantic::embedder` and `configure_embedder` at `cl_wiki::semantic::configure`. `ServerConfig` carries a `Host`. When `serve` starts, it calls `configure_embedder` with the settings in effect. The settings route calls it again when settings change. The background embedding job calls `embedder` to get the embedder to use.

Tests override fields with struct update syntax. The embedding job tests replace `embedder` with stand-ins: slow, failing, or down until released, and keep the default `configure_embedder` only after they have set the embedder slot to the word-form embedder themselves.

## Items

Declared as `pub struct Host`.

Members:

- `fn default() -> Self` — public method, returns `Self`; called by `run`.

## Depends on

- [[Semantic Module]] — uses `configure`, `embedder`
- [[Resolved]] — uses `Resolved`
- [[Embedder]] — uses `Embedder`

## Used by

- [[cl-server]] — from `config`, `host`
- [[Api Module]] — from `fixture`
- [[Serve Module]] — from `run`
- [[ServerConfig]] — from `ServerConfig`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The API and embedding job tests build servers with their own `Host`, so they hold in place that the backend takes its embedder only through `Host`: a stand-in is used by the job, and no real model server is called. The shutdown test of the API suite builds a `Host` for a real `serve` too, and a job test starts a real `serve` with a stand-in embedder that fails at the start. The flood tests beside the routes use a `Host` that has no embedder at all and a `configure_embedder` that does nothing.

The route tests replace only `configure_embedder`, so that one test cannot change the embedder of another. The job tests replace only `embedder` and keep the default `configure_embedder`, after they set the process's embedder slot to the word-form embedder. So the default `configure_embedder` runs in those tests, but no test checks that it makes the settings' embedder the program's embedder, or that a settings change calls it again. The default `embedder` pointer is not checked by a test.

## Gotchas

- The program has one embedder slot for all backends. A test that ran many backends in one process and changed it would change the embedder of other tests. The API tests therefore leave `configure_embedder` alone, and the embed job tests live in a test program of their own and set the slot once before each harness.
- `Host` is `Copy` and holds plain function pointers, so a test stand-in cannot capture state; the tests use statics for counters and gates.

## See also

- [[_index]]
- [[cl-server]]
