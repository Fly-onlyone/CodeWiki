---
tags: [core, cw-server]
---

# Job (cw-server)

> A job as a page shows it.

## Source

- `crates/cw-server/src/embed_job.rs` — definition of `Job`

## Items

Declared as `pub(crate) struct Job`.

## Depends on

- [[Phase]] — uses `Phase`

## Used by

- [[Jobs (cw-server)]] — from `Jobs`, `begin`, `change`, `snapshot`

## Tested by

- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test embed_job
```

## See also

- [[_index]]
- [[Embed Job Module]]
