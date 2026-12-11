---
tags: [core, cw-server, module]
---

# Repos Module (api)

> Repositories: the list, the update, the git hook and the workspace views.

## Source

- `crates/cw-server/src/api/repos.rs` — module `cw_server::api::repos`

## How it works

1. `write_explanation` in [[Notes Module (api)]] calls `approve_everything`. `approve_everything` calls `load_in` in [[Proposal Review Module]], then `approve_waiting` in [[Explanations Module]], then `index_notes` in [[Service Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- [[Repo (api)]] — resolved repository: its root folder and its index.
- `pub(super) struct ListedRepo` — A registered repository as `GET /v1/repos` lists it. `present` is worked out on each request, on this machine, where the paths are; it is never written to `repos.json`.
- `pub(super) async fn list_repos(State(state): State<AppState>) -> Api<Vec<ListedRepo>>` — internal function, returns `Api<Vec<ListedRepo>>`; called by `routes`.
- `pub(super) struct AddRepo` — internal struct; used by `add_repo`.
- `add_repo` — internal function, returns `Api<crate::repos::RepoEntry>`; called by `routes`.
- `get_repo` — internal function, returns `Api<crate::repos::RepoEntry>`; called by `routes`.
- `remove_repo` — internal function, returns `Api<Value>`; called by `routes`.
- `pub(super) fn approve_everything(state: &AppState, repo: &Repo) -> Vec<explanations::Decided>` — when the review mode is `Mode::ApproveAll`, approve every proposal of the repository that waits, retire proposals included, and index the notes they wrote. The caller holds the write lock. A proposal that cannot be approved stays for a person, and so does any fault: this only logs, so it never fails the request that made the proposals. Returns the proposals it approved, so that the answer to the request can say they are applied and do not wait.
- `fn run_update(state: &AppState, id: &str) -> Result<cw_wiki::Report>` — Re-index a repository and bring its wiki up to date, holding the write lock. Shared by the update route and the git webhook.
- `update_repo` — internal function, returns `Api<cw_wiki::Report>`; called by `routes`.
- `pub(super) const WEBHOOK_BODY_LIMIT: usize` — largest webhook body accepted; GitHub caps push payloads at 25 MB.
- `fn webhook_signed(secret: &str, headers: &HeaderMap, body: &[u8]) -> bool` — true when the request proves knowledge of the webhook secret: GitHub's `X-Hub-Signature-256` (HMAC-SHA256 of the raw body, hex) or GitLab's `X-Gitlab-Token` (the secret itself).
- `fn pushed_names(payload: &Value) -> Vec<String>` — folder names a push payload may refer to: GitHub's `repository.name` and `repository.full_name`, GitLab's `project.name` and `project.path_with_namespace`. Namespaced names contribute their last segment.
- `git_hook` — push webhook from a git host: update the wiki of the registered repository whose folder is named like the pushed one. The update runs after the response is sent; a host waits only a few seconds for an answer.
- `pub(super) async fn workspace_view(State(state): State<AppState>) -> Api<workspace::Workspace>` — internal function, returns `Api<workspace::Workspace>`; called by `routes`.
- `workspace_contracts` — internal function, returns `Api<workspace::WorkspaceContractsView>`; called by `routes`.
- `repo_contracts` — internal function, returns `Api<cw_wiki::contracts::RepoContracts>`; called by `routes`.
- `reindex_repo` — internal function, returns `Api<Value>`; called by `routes`.

And 1 more private item with no comment.

## Depends on

- [[Repos Module]] — uses `RepoEntry`, `add`, `get`, `load`
- [[Workspace Module (cw-server)]] — uses `Workspace`, `WorkspaceContractsView`, `repo_contracts`, `workspace`
- [[Api Module]] — uses `Api`, `ApiError`, `blocking`, `into_response`
- [[Service Module]] — uses `index_notes`, `reindex`, `update_in`
- [[Repo (api)]] — uses `Repo`, `index`, `open`
- [[Hash Module]] — uses `constant_time_eq`, `hmac_sha256`
- [[Proposal Review Module]] — uses `APPROVE_ALL_BY`, `load_in`
- [[Explanations Module]] — uses `Decided`, `approve_waiting`

## Used by

- [[Api Module]] — from `routes`
- [[Notes Module (api)]] — from `write_explanation`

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
