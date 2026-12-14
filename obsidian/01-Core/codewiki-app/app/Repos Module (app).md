---
tags: [core, codewiki-app, module]
---

# Repos Module (app)

> Module `codewiki_app::app::repos` defining 8 items, including `parse_repos`, `listed`, and `read_auto_explain`.

## What it does

This file handles the projects of the app: the repositories the backend knows, which one is open, and its notes. It opens a folder, registers it, forgets one, switches repository, reloads notes and proposals, and decides which page a launch lands on. It also holds the functions that turn the backend's JSON into the app's lists.

## Source

- `crates/codewiki-app/src/app/repos.rs` — module `codewiki_app::app::repos`

## How it works

`reach` connects to a backend (a full start, or a probe only), optionally registers the folder the app was started on, and lists the repositories with `registered_repos`. `parse_repos` splits the list into those whose folders exist and those that are missing. A backend too old to say counts every folder as present.

`open_folder` shows the folder prompt, and `open_repo_folder` registers the path off the UI thread, takes the new list and opens the repository. `select_repo` is the switch: it checks `can_leave`, remembers the repository as recent, loads its folder state, clears the old notes, filters, history and extra tabs, then calls `refresh`. `refresh` loads notes and proposals with `load_notes` and lands as `Landing` says: stay, wiki map, the launch's view, or review. A repository with no notes lands on Home, which offers a sync.

`open_startup_view` maps the launch argument (`graph:`, `review:`, `edit:`, `settings:`, `file:` and others) to a page or command, so other tools can open the app on a view.

`listed` builds Home's project rows. A worktree is no project, except the open one, and a project row counts its worktrees.

`read_auto_explain` reads the auto explain switch files in the data folder.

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

## Gotchas

- `registered_repos`, `reach` and `load_notes` block. Run them off the UI thread.
- Forgetting a repository deletes nothing on disk, and opening the folder again registers it under the same id. A missing folder is kept in the recent list so it keeps its place when the folder comes back.
- Leaving a page with unsaved edits is refused with "Save or discard your edits first." for open, switch and forget.
- A launch that names only the open repository changes nothing, and clears `asked` so the next launch is not mistaken for it.
- New proposals are counted from what was just loaded, so those of the app's own sync are no news.
- No test file reaches this code through the index, although tests of `parse_repos` sit in the app's own test file.

## See also

- [[_index]]
- [[codewiki-app]]
