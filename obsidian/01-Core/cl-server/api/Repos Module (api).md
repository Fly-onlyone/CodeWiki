---
tags: [core, cl-server, module]
---

# Repos Module (api)

> Repositories: the list, the update, the git hook and the workspace views.

## What it does

This module holds the routes that manage the registered repositories: list, add, get and remove; update a wiki; reindex; the push webhook from a git host; and the workspace and contract views across repositories. It also holds `Repo`, the handle other routes use, and `approve_everything`, which applies waiting proposals when the user chose to approve all.

## Source

- `crates/cl-server/src/api/repos.rs` — module `cl_server::api::repos`

## How it works

`list_repos` lists the repositories with a `present` flag worked out on each request and never saved. A linked worktree whose folder is gone is left out of the list. It is also forgotten, but only if the write lock is free at that moment; otherwise a later listing tries again.

`add_repo` answers a folder that is already listed without the write lock. The MCP bridge calls it before every tool call, so waiting behind each sync and saved note would stall every reader (issue 36). A folder this machine does not have is refused without the lock too. A new folder, or a list that cannot be read just then, goes through `crate::repos::add` under the lock. `remove_repo` takes the lock.

`run_update` records that an update is running and takes the write lock. If another update of this repository began after this call was made, and succeeded, its report is returned and nothing runs again. So several note writers that sync at once cost one sync. Otherwise it calls `service::update_in`, then `approve_everything` after a success, then `embed_job::after_update` and signals that notes changed.

`git_hook` needs a configured webhook secret, or answers 404. It checks a GitHub HMAC signature or a GitLab token with constant time comparison, parses the JSON, and finds the registered repository whose name matches a pushed name, in lower case. It answers 202 at once and runs the update in a detached task.

`approve_everything` does nothing unless the review mode is approve all. It approves each waiting proposal, logs and leaves failures to a person, and indexes the notes written.

## Items

- [[Repo (api)]] — resolved repository: its root folder and its index.
- `pub(super) struct ListedRepo` — A registered repository as `GET /v1/repos` lists it. `present` is worked out on each request, on this machine, where the paths are; it is never written to `repos.json`.
- `pub(super) async fn list_repos(State(state): State<AppState>) -> Api<Vec<ListedRepo>>` — internal function, returns `Api<Vec<ListedRepo>>`; called by `routes`.
- `pub(super) struct AddRepo` — internal struct; used by `add_repo`.
- `add_repo` — internal function, returns `Api<crate::repos::RepoEntry>`; called by `routes`.
- `get_repo` — internal function, returns `Api<crate::repos::RepoEntry>`; called by `routes`.
- `remove_repo` — internal function, returns `Api<Value>`; called by `routes`.
- `pub(super) fn approve_everything(state: &AppState, repo: &Repo) -> Vec<explanations::Decided>` — when the review mode is `Mode::ApproveAll`, approve every proposal of the repository that waits, retire proposals included, and index the notes they wrote. The caller holds the write lock. A proposal that cannot be approved stays for a person, and so does any fault: this only logs, so it never fails the request that made the proposals. Returns the proposals it approved, so that the answer to the request can say they are applied and do not wait.
- `pub(super) fn run_update(state: &AppState, id: &str) -> Result<cl_wiki::Report>` — Re-index a repository and bring its wiki up to date, holding the write lock. Shared by the update route and the git webhook. Several note writers start with a sync each. One that waited for the lock while another update of the repository began and ended is answered by that one: it read every file after this call was made.
- `update_repo` — internal function, returns `Api<cl_wiki::Report>`; called by `routes`.
- `pub(super) const WEBHOOK_BODY_LIMIT: usize` — largest webhook body accepted; GitHub caps push payloads at 25 MB.
- `fn webhook_signed(secret: &str, headers: &HeaderMap, body: &[u8]) -> bool` — true when the request proves knowledge of the webhook secret: GitHub's `X-Hub-Signature-256` (HMAC-SHA256 of the raw body, hex) or GitLab's `X-Gitlab-Token` (the secret itself).
- `fn pushed_names(payload: &Value) -> Vec<String>` — folder names a push payload may refer to: GitHub's `repository.name` and `repository.full_name`, GitLab's `project.name` and `project.path_with_namespace`. Namespaced names contribute their last segment.
- `git_hook` — push webhook from a git host: update the wiki of the registered repository whose folder is named like the pushed one. The update runs after the response is sent; a host waits only a few seconds for an answer.
- `pub(super) async fn workspace_view(State(state): State<AppState>) -> Api<workspace::Workspace>` — internal function, returns `Api<workspace::Workspace>`; called by `routes`.
- `workspace_contracts` — internal function, returns `Api<workspace::WorkspaceContractsView>`; called by `routes`.
- `repo_contracts` — internal function, returns `Api<cl_wiki::contracts::RepoContracts>`; called by `routes`.
- `reindex_repo` — internal function, returns `Api<Value>`; called by `routes`.

And 1 more private item with no comment.

## Depends on

- [[Repos Module]] — uses `RepoEntry`, `add`, `find`, `folder`
- [[Workspace Module (cl-server)]] — uses `Workspace`, `WorkspaceContractsView`, `repo_contracts`, `workspace`
- [[Api Module]] — uses `Api`, `ApiError`, `blocking`, `into_response`
- [[Service Module]] — uses `index_notes`, `reindex`, `update_in`
- [[Repo (api)]] — uses `Repo`, `index`, `open`
- [[Hash Module]] — uses `constant_time_eq`, `hmac_sha256`
- [[Proposal Review Module]] — uses `APPROVE_ALL_BY`, `load_in`
- [[Explanations Module]] — uses `Decided`, `approve_waiting`

## Used by

- [[Api Module]] — from `routes`, `syncs_that_wait_together_run_once`
- [[Notes Module (api)]] — from `write_explanation`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The API tests drive these routes through a real router and a fixture repository. They check that the repository list says whether each folder exists, that this flag is never written to `repos.json`, and that removing an entry keeps the repository's vault. Adding a path twice gives the same entry, and a path that does not exist is refused. A linked worktree is filed under its repository and forgotten with its index when its folder goes. The status shows an update only while it runs, also when the update fails.

The webhook tests check that the route is off without a secret, that a bad or missing signature or token is refused, that a signature covers the exact bytes, and that a GitHub and a GitLab push start the update of the matching repository. The proposal tests check `approve_everything`: with approve everything an update approves what it queues and says so, and in the other modes the proposal waits. The analysis tests check the workspace and contract views.

Tests beside the routes, in `crates/cl-server/src/api/tests.rs`, check that while a writer holds the lock a listed project is found, a folder of another machine is refused and the list does not wait to forget a worktree. They also check that two syncs that waited together run once while a later one runs again.

Left unprotected: the 25 MB webhook body limit, a failed update followed by a waiting one, and the answer of the reindex route.

## Gotchas

- The hook answers before the update runs; the outcome shows only in the repository status and the log.
- `approve_everything` must be called with the write lock held, and it never fails the request: a fault is logged and the proposal waits.
- The webhook body is limited to 25 MB.
- `run_update` marks the update as running before it waits for the lock, so a queued update looks active.
- Only a successful update can answer a waiting one. After a failed update, the next waiting call runs its own.

## See also

- [[_index]]
- [[cl-server]]
