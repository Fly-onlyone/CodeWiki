---
tags: [core, cw-server]
---

# Phase

> `Phase` enum defined in `cw_server::embed_job` with 1 methods.

## Source

- `crates/cw-server/src/embed_job.rs` — definition of `Phase`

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

## See also

- [[_index]]
- [[Embed Job Module]]
