---
tags: [core, cw-server]
---

# Host

> What the backend asks of the program it runs in: the embedder it embeds with.

## What it does

A test replaces it with stand-ins, so that it calls no model server and its settings stay its own.

## Source

- `crates/cw-server/src/lib.rs` — definition of `Host`

## How it works

1. `run` in [[Serve Module]] calls `default`.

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

## See also

- [[_index]]
- [[cw-server]]
