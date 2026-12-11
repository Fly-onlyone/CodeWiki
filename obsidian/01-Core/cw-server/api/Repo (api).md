---
tags: [core, cw-server]
---

# Repo (api)

> Resolved repository: its root folder and its index.

## Source

- `crates/cw-server/src/api/repos.rs` — definition of `Repo`

## How it works

1. `blast_radius` and `change_risk` in [[Analysis Module (api)]], and 39 more, call `open`. `open` calls `get` in [[Repos Module]].

## Items

Declared as `pub(super) struct Repo`.

Members:

- `pub(super) fn open(state: &AppState, id: &str) -> Result<Self>` — internal method, returns `Result<Self>`; called by `approve_proposal`, `ask`, `blast_radius`, `change_risk` and 37 more.
- `pub(super) fn index(&self) -> Result<Index>` — internal method, returns `Result<Index>`.
- `pub(super) fn vault(&self) -> PathBuf` — internal method, returns `PathBuf`.

## Depends on

- [[cw-core]] — uses `VAULT_DIR`
- [[Error Module]] — uses `Result`
- [[Repos Module]] — uses `get`
- [[Service Module]] — uses `open_index_in`
- [[Index]] — uses `Index`
- [[AppState]] — uses `AppState`

## Used by

- [[Analysis Module (api)]] — from `blast_radius`, `change_risk`, `coverage`, `create_decision`
- [[Notes Module (api)]] — from `list_explanations`, `list_notes`, `read_explanation`, `read_note`
- [[Query Module (api)]] — from `ask`, `context`, `dependency_path`, `find_symbols`
- [[Review Module (api)]] — from `approve_proposal`, `decide_proposals`, `get_proposal`, `list_proposals`
- [[Repos Module (api)]] — from `approve_everything`, `reindex_repo`, `run_update`

## Tested by

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## See also

- [[_index]]
- [[Repos Module (api)]]
