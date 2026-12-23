---
tags: [core, codelore-app, module]
---

# Repos Module (app)

> Module `codelore_app::app::repos` defining 10 items, including `startup_command`, `parse_repos`, and `listed`.

## What it does

This file handles the projects of the app: the repositories the backend knows, which one is open, and its notes. It opens a folder, registers it, forgets one, switches repository, reloads notes and proposals, and decides which page a launch lands on. It also holds the functions that turn the backend's JSON into the app's lists.

## Source

- `crates/codelore-app/src/app/repos.rs` — module `codelore_app::app::repos`

## How it works

`reach` connects to a backend (a full start, or a probe only), optionally registers the folder the app was started on, and lists the repositories with `registered_repos`. `parse_repos` splits the list into those whose folders exist and those that are missing. A backend too old to say counts every folder as present.

`open_folder` shows the folder prompt, and `open_repo_folder` registers the path off the UI thread, takes the new list and opens the repository. `select_repo` is the switch: it checks `can_leave`, remembers the repository as recent, loads its folder state, then clears the old notes, `list_rev`, filters, history and extra tabs, and calls `refresh`.

`refresh` notes the `notes_rev` the app knows, loads notes and proposals with `load_notes`, and lands as `Landing` says: stay, wiki map, the launch's view, or review. A repository with no notes lands on Home, which offers a sync.

Two functions keep the loaded notes. `take_note_list` stores only the note list, with the `notes_rev` it was read at (`list_rev`), and refilters the sidebar. The status poll uses it when `notes_rev` moves, so the proposals stay as they were and a proposal is not counted as known before its notice. `take_notes` calls it and then also takes the proposals and records them as loaded, so those of the app's own sync are no news.

`open_startup_view` maps the launch argument to a page or command: `home:`, `graph:`, `review:`, `agent:`, `edit:`, `palette:`, `settings:`, `file:`, the names `startup_command` knows (such as `health:`), or a note name. A word with a colon that names no view (`names_no_view`) opens Home with an error line.

`listed` builds Home's project rows. A worktree is no project, except the open one, and a project row counts its worktrees.

`read_auto_explain` reads the auto explain switch files in the data folder.

## Items

- `pub(crate) fn startup_command(argument: &str) -> Option<Command>` — the view a start argument such as `health:` names, if it is one that a command opens.
- `pub(crate) fn names_no_view(argument: &str) -> bool` — whether a start argument is a view name (it ends in a colon) that no view has. `file:` and the forms with a suffix are handled before; a drive such as `C:` is a path, not a view.
- `pub(crate) fn parse_repos(value: &Value) -> (Vec<Repo>, Vec<Repo>)` — the registered repositories, split into those whose folders are there and those whose folders are gone. A backend from before the list said so counts every folder as there.
- `pub(crate) fn registered_repos(backend: &Backend) -> Result<(Vec<Repo>, Vec<Repo>), String>` — the registered repositories whose folders are there, and those whose folders are not found. Nothing is forgotten here: a folder can be away for a while. Blocks; run it off the UI thread.
- `pub(crate) type Reached = (Backend, Vec<Repo>, Vec<Repo>, Option<String>)` — A backend just reached, with its registered repositories (those whose folders are there, and those whose folders are not found) and the id of the folder the app was started on.
- `reach` — reach a backend as `attempt` allows and list its repositories. With `register`, also register the folder the app was started on; failure there is not fatal, the user may have other repositories. `current` is the backend in use, which a replace stops first. Blocks; run it off the UI thread.
- `pub(crate) fn load_notes(backend: &Backend, id: &str) -> Result<(Value, Value), String>` — the notes of repository `id` and its proposals. Blocks; run it off the UI thread.
- `pub(crate) fn read_auto_explain() -> Option<cl_core::auto_explain::Count>` — how many notes auto explaining explains in a session, or `None` while it is off: `auto-explain.txt` and `auto-explain-count.txt` in the data directory, which the app reads itself, as it does the folders kept from agents.
- `pub(crate) fn parse_notes(value: &Value) -> Vec<NoteInfo>` — internal function, returns `Vec<NoteInfo>`; called by `AppView::note_not_found`, `AppView::reload_note_list`, `AppView::take_notes`.
- `listed` — the projects Home lists from `repos`. A worktree is no project; the one that is open (`current`) is still shown, so that Home says where the app is. A project's row says how many worktrees it has, counted in `all`. Home's list, its search and the keys of the search all go by this.

## Depends on

- [[Backend]] — uses `Backend`, `connect`, `find`, `repo_id`
- [[codelore-app]] — uses `NoteInfo`, `Repo`, `main`
- [[Auto Explain Module]] — uses `load`, `load_count`
- [[Paths Module]] — uses `data_dir`
- [[Connection Module]] — uses `Attempt`
- [[Home Module]] — uses `OPEN`
- [[Palette Module]] — uses `Command`
- [[Startup Module]] — uses `repo`

## Used by

- [[codelore-app]] — from `assemble`, `connect`, `forget_repo`, `home_doc`
- [[App Module]] — from `a_linked_worktree_is_known_as_one`, `a_start_argument_names_a_view_or_is_no_note`, `the_repository_list_splits_present_from_missing`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## Gotchas

- `registered_repos`, `reach` and `load_notes` block. Run them off the UI thread.
- Forgetting a repository deletes nothing on disk, and opening the folder again registers it under the same id. A missing folder is kept in the recent list so it keeps its place when the folder comes back.
- Leaving a page with unsaved edits is refused with "Save or discard your edits first." for open, switch and forget.
- A launch that names only the open repository changes nothing, and clears `asked` so the next launch is not mistaken for it.
- A mistyped view such as `xyz:` is told as an error on Home. A drive such as `C:` and `file:` are not taken for a mistyped view.
- `list_rev` is reset when another repository is opened, so a note list of the old repository is never judged against the new one's count.
- Only `take_notes` counts proposals as loaded. Do not use it for a list read because the notes changed.
- `backend_to_stop` names no backend when one was chosen with `CODELORE_URL`, or while an update is installing: neither is the app's to stop on quit.
- The index finds no test file that reaches this code, although tests of `parse_repos`, `startup_command` and `names_no_view` sit in the app's own test file.

## See also

- [[_index]]
- [[codelore-app]]
