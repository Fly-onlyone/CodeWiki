---
tags: [core, cw-server]
---

# Repo (api)

> Resolved repository: its root folder and its index.

## What it does

`Repo` is the small handle that almost every repository route starts from. It turns the id in the URL into the repository's root folder and gives access to its index and its vault folder. Without it each handler would repeat the lookup in the repository list and the opening of the index.

## Source

- `crates/cw-server/src/api/repos.rs` — definition of `Repo`

## How it works

`Repo::open` reads the data folder from the server state and asks the repository list (`crate::repos::get`) for the entry with that id. An unknown id is an error from that call. The handle stores the root path and the data folder. `Repo::index` opens the index for this root in the data folder through `service::open_index_in`. `Repo::vault` joins the root with the vault folder name.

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

## What the tests protect

The api tests reach `Repo` through every route that takes a repository id: notes, search, tests, status, proposals, and the full repository flow. The job tests register a repository and update it, which opens a `Repo` too.

They hold in place that a registered repository opens and answers, and that an unknown id is a not found answer: an update of an unknown repository, the contracts of one, and the status of a repository after it was removed all answer 404. A linked worktree opens its own index, kept under its own id, and that index is removed when the worktree is forgotten.

Left unprotected: that `index` opens the right file for a repository whose folder was moved, and the vault path of a repository with no vault yet, which a test for a never-synced repository only touches through the test routes.

## Gotchas

- `open` does not check that the folder exists; a missing folder shows up later, when the index or the vault is used.
- `Repo` holds no lock. Routes that write take the write lock themselves after opening it.

## See also

- [[_index]]
- [[Repos Module (api)]]
