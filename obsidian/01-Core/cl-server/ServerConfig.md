---
tags: [core, cl-server]
---

# ServerConfig

> `ServerConfig` struct defined in `cl_server`.

## What it does

`ServerConfig` holds everything the backend needs to start: the data folder for indexes and the repository list, the secret token every client presents, an optional webhook secret, a flag that says whether clients may change settings, a function that reads environment variables, and the [[Host]]. The program builds one and passes it to `serve` or `router`.

## Source

- `crates/cl-server/src/lib.rs` — definition of `ServerConfig`

## How it works

`serve` and `router` move the config into the shared server state. Handlers read `data_dir` for each repository, check the bearer token on every route except health, and use `webhook_secret` to verify signed calls to the git hook route; with `None` that route is off. `settings_writable` decides whether `PUT /v1/settings` is allowed. `env` is called when settings are resolved, so a test can give an empty or fixed environment. `host` supplies the embedder hooks. `data_dir` also holds the repository list that `GET /v1/status` reads to find each vault.

## Items

Declared as `pub struct ServerConfig`.

## Depends on

- [[Host]] — uses `Host`

## Used by

- [[cl-server]] — from `config`, `router`, `serve`, `shutdown_route_ends_serve`
- [[Api Module]] — from `fixture`
- [[Serve Module]] — from `run`
- [[Inner]] — from `Inner`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The api and embed job tests build a `ServerConfig` with a temporary data folder, a fixed token, a no-op environment and a test `Host`. They check that the token guards every route but health, that shutdown needs the token, and that a server which is not writable gives no job route (the embed job tests). Two tests build a config for a real `serve` on port 0: one checks that the shutdown route ends it, the other that a backend that starts behind tries its embedding once.

They leave the webhook secret path outside these two files (every test sets `webhook_secret` to `None`), and nothing checks that real process environment reading works, since tests replace `env`. `settings_writable: true` is the only value the API tests use; the refusal is checked by the job tests.

## Gotchas

- `settings_writable` should be false for a server that listens beyond this machine. Otherwise someone with the token could point a provider address at their own host and be sent the API key.
- `env` must be `cl_core::settings::process_env` outside tests, or a variable will not override settings.
- The token is a secret: never log it or copy it into a note.

## See also

- [[_index]]
- [[cl-server]]
