---
tags: [core, cw-server]
---

# Host

> What the backend asks of the program it runs in: the embedder it embeds with.

## What it does

`Host` is the small set of hooks through which the backend reaches the program around it. Today it holds two function pointers: one that returns the embedder used for background embedding, and one that makes the embedder named by the settings the program's embedder. A real run uses `Host::default`. A test builds its own `Host`, so no model server is called and one test's settings do not leak into another.

## Source

- `crates/cw-server/src/lib.rs` — definition of `Host`

## How it works

`Host::default` points `embedder` at `cw_wiki::semantic::embedder` and `configure_embedder` at `cw_wiki::semantic::configure`. `ServerConfig` carries a `Host`. When `serve` starts, it calls `configure_embedder` with the settings in effect. The settings route calls it again when settings change. The background embedding job calls `embedder` to get the embedder to use.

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

- [[cw-server]] — from `config`, `host`
- [[Serve Module]] — from `run`
- [[ServerConfig]] — from `ServerConfig`

## Tested by

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

The api and embed job tests build servers with their own `Host`, so they hold in place that the backend takes its embedder only through `Host`: a stand-in is used by the job, and no real model server is called. The shutdown test in the repository file of the API suite builds a `Host` for a real `serve` too. They check the behaviour of the server on top of it, not `Host::default` itself. The default wiring to `cw_wiki::semantic` is never exercised by a test, because every test replaces or disables it.

## Gotchas

- The program has one embedder slot for all backends. A test that ran many backends in one process and configured it would change the embedder of other tests, so tests leave `configure_embedder` as a no-op.
- `Host` is `Copy` and holds plain function pointers, so a test stand-in cannot capture state; the tests use statics for counters and gates.

## See also

- [[_index]]
- [[cw-server]]
