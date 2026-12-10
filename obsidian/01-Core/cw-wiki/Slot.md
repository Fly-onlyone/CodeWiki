---
tags: [core, cw-wiki]
---

# Slot

> The place that holds the embedder in use.

## What it does

Holds the one embedder a process uses for semantic search, behind a lock, so another can be swapped in while the program runs. A single static `Slot` serves the whole process. The backend reconfigures it when the user changes the embedding settings, so no restart is needed.

## Source

- `crates/cw-wiki/src/semantic.rs` — definition of `Slot`

## How it works

The slot starts empty, meaning nothing was chosen. The first `get` takes the write lock and fills it from the environment alone (`from_env`). `configure` builds an embedder from the resolved settings and replaces the slot content. `get` hands out an `Arc` clone, so work that already took the old embedder finishes with it. The stored value has two levels: not chosen yet, or chosen as an embedder or as none. A failed build is logged and stored as none.

## Items

Declared as `pub struct Slot`.

Members:

- `pub const fn new() -> Self` — public method, returns `Self`; called by `EMBEDDER`, `Slot::default`.
- `pub fn get(&self) -> Option<Arc<dyn Embedder>>` — the embedder in use. Before `Slot::configure` is called it is the one the environment alone names, so a program that never reads the settings file (a test, above all) is not changed by one.
- `pub fn configure(&self, resolved: &Resolved)` — use the embedder the settings in effect name, from now on.
- `fn default() -> Self` — public method, returns `Self`.

## Depends on

- [[cw-embed]] — uses `from_env`, `from_settings`
- [[Semantic Module]] — uses `built`, `embedder`
- [[Resolved]] — uses `Resolved`
- [[Embedder]] — uses `Embedder`

## Used by

- [[Semantic Module]] — from `EMBEDDER`, `configure`

## Tested by

13 tests inline in `crates/cw-wiki/src/semantic.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-wiki --lib semantic::
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

An inline test targets the slot directly: the slot takes another embedder while the old one is in use, and work that already holds the old embedder finishes with it. Other inline tests of [[Semantic Module]] use the slot only as a way to pass an embedder; the newer one about a note titled like the query does not use the slot at all, since it passes an embedder to the search function.

The server tests start a backend with stand-in embedders: one held on a gate, one that fails, one that is down and then up, one that is off. They show that a change of embedder reaches running jobs and that a failure is reported with its reason. The API tests read the embedder name that the saved settings give.

Left unprotected: the first `get` that fills the slot from the environment alone, a lock poisoned by a panic, and a build that fails and is stored as none. No test names them.

## Gotchas

- Before `configure` is called, only the environment counts. A program that never reads the settings file, a test above all, is not changed by one.
- A lock poisoned by a panic is recovered, not propagated.
- A setting that cannot be used turns semantic search off, and a later good one turns it on again.

## See also

- [[_index]]
- [[Semantic Module]]
