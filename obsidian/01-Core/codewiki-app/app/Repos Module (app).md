---
tags: [core, codewiki-app, module]
---

# Repos Module (app)

> Module `codewiki_app::app::repos` defining 8 items, including `parse_repos`, `listed`, and `read_auto_explain`.

## Source

- `crates/codewiki-app/src/app/repos.rs` — module `codewiki_app::app::repos`

## How it works

1. `AppView::forget_repo` and `AppView::open_repo_folder` in [[codewiki-app]] call `registered_repos`. `registered_repos` calls `parse_repos`.
2. `AppView::connect` and `AppView::supervise` in [[codewiki-app]] call `reach`. `reach` calls `Backend::connect`, then `Backend::find` (both in [[Backend]]), then `registered_repos`.
3. `AppView::reload_notes` and `AppView::refresh` in [[codewiki-app]] call `load_notes`.
4. `AppView::assemble` and `AppView::show_page` in [[codewiki-app]], and 1 more, call `read_auto_explain`. `read_auto_explain` calls `data_dir` in [[Paths Module]], then `load`, then `load_count` (both in [[Auto Explain Module]]).
5. `AppView::take_notes` in [[codewiki-app]] calls `parse_notes`.

1 more entry point: `listed`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(crate) fn parse_repos(value: &Value) -> (Vec<Repo>, Vec<Repo>)` — the registered repositories, split into those whose folders are there and those whose folders are gone. A backend from before the list said so counts every folder as there.
- `pub(crate) fn registered_repos(backend: &Backend) -> Result<(Vec<Repo>, Vec<Repo>), String>` — the registered repositories whose folders are there, and those whose folders are not found. Nothing is forgotten here: a folder can be away for a while. Blocks; run it off the UI thread.
- `pub(crate) type Reached = (Backend, Vec<Repo>, Vec<Repo>, Option<String>)` — A backend just reached, with its registered repositories (those whose folders are there, and those whose folders are not found) and the id of the folder the app was started on.
- `pub(crate) fn reach(attempt: connection::Attempt, register: bool) -> Result<Reached, String>` — reach a backend as `attempt` allows and list its repositories. With `register`, also register the folder the app was started on; failure there is not fatal, the user may have other repositories. Blocks; run it off the UI thread.
- `pub(crate) fn load_notes(backend: &Backend, id: &str) -> Result<(Value, Value), String>` — the notes of repository `id` and its proposals. Blocks; run it off the UI thread.
- `pub(crate) fn read_auto_explain() -> Option<cw_core::auto_explain::Count>` — how many notes auto explaining explains in a session, or `None` while it is off: `auto-explain.txt` and `auto-explain-count.txt` in the data directory, which the app reads itself, as it does the folders kept from agents.
- `pub(crate) fn parse_notes(value: &Value) -> Vec<NoteInfo>` — internal function, returns `Vec<NoteInfo>`; called by `AppView::take_notes`.
- `listed` — the projects Home lists from `repos`. A worktree is no project; the one that is open (`current`) is still shown, so that Home says where the app is. A project's row says how many worktrees it has, counted in `all`. Home's list, its search and the keys of the search all go by this.

## Depends on

- [[Backend]] — uses `Backend`, `connect`, `find`, `repo_id`
- [[codewiki-app]] — uses `NoteInfo`, `Repo`, `main`
- [[Auto Explain Module]] — uses `load`, `load_count`
- [[Connection Module]] — uses `Attempt`
- [[Home Module]] — uses `OPEN`
- [[Startup Module]] — uses `repo`
- [[Paths Module]] — uses `data_dir`
- [[Kept (live)]] — uses `Kept`

## Used by

- [[codewiki-app]] — from `assemble`, `connect`, `forget_repo`, `home_doc`
- [[App Module]] — from `a_linked_worktree_is_known_as_one`, `the_repository_list_splits_present_from_missing`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
