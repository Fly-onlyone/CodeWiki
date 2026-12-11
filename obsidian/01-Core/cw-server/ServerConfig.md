---
tags: [core, cw-server]
---

# ServerConfig

> `ServerConfig` struct defined in `cw_server`.

## Source

- `crates/cw-server/src/lib.rs` — definition of `ServerConfig`

## Items

Declared as `pub struct ServerConfig`.

## Depends on

- [[Host]] — uses `Host`

## Used by

- [[cw-server]] — from `config`, `router`, `serve`, `shutdown_route_ends_serve`
- [[Serve Module]] — from `run`
- [[Inner]] — from `Inner`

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
