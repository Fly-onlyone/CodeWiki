---
tags: [core, codelore-app, module]
---

# Home Module

> Home: the page the app starts on, with every registered project, and what it lists, matches and says of each.

## What it does

This file builds Home, the page the app starts on. It lists every registered project, with a way to open a folder, a search field, offers to update or sync, and a list of projects whose folders went missing. It also decides whether coding agents are kept out of each project's folder, which Home shows with a shield.

## Source

- `crates/codelore-app/src/live/home.rs` — module `codelore_app::live::home`

## How it works

`home_page` turns a `HomeInput` into a `Doc`. It adds an update alert when a newer version waits, a sync alert when the open project has no wiki, the search block when any project is listed, and an Open folder row. Under "Recent projects" it lists `by_recency`, which puts opened projects first in the order of the recent list, then the others by name. With a query, `home_matches` filters instead: names that contain the text first, then folders where a folder name or a word in it starts with it (`path_matches`). The highlighted row, which a key would open, shows only while filtering.

`project_row` writes each row's detail line: Open now, worktree marks, the kept-from-agents state, then the path. The marks come first because a long path is cut at its end. Two asides sit on the row: keep agents out or let them in, and remove from list.

Missing projects get their own "Folder not found" section, with a Remove button, and hide while the list is filtered.

`kept_by` works out the `Kept` state from the agents-off entries and the folder.

## Items

- [[Kept (live)]] — whether coding agents are kept out of a project's registered folder.
- `pub static OPEN: Kept` — the state of a project that has none of its own.
- `pub fn kept_by(entries: &[PathBuf], folder: &str) -> Kept` — how `entries` keep agents out of `folder`. A parent entry wins over the folder's own: removing the own entry would leave the folder kept. It looks at the file system (a link is followed), so the app works it out when Home's data is refreshed, never while a page is built.
- [[Project]] — A registered repository, as Home lists it.
- `pub fn home_has_search(listed: usize) -> bool` — whether Home shows its search field: when it lists any project, which the field filters. `listed` is how many it lists. The app asks too, before it gives the field the focus: a field that is not drawn would take the keys from everything.
- `pub struct HomeInput<'a>` — what Home is made from.
- `pub fn home_page(home: &HomeInput) -> Doc` — the page the app starts on: a way to open a folder, and every registered repository, the ones opened most recently first.
- `fn project_row(project: Project, open: bool, highlighted: bool) -> Row` — A project's row on Home: its marks and folder, and its asides, to keep agents out or let them in and to take it off the list. `open` says that it is the open project, `highlighted` that a key would open it.
- `pub(super) fn by_recency<'a>(projects: &[Project<'a>], recent: &[String]) -> Vec<Project<'a>>` — `projects` in the order of `recent`, then the ones never opened in the app, by name.
- `home_matches` — the projects Home lists that `query` matches, ignoring case: those whose name holds it, then those whose folder matches it (`path_matches`), each in the order of the list (`by_recency`). None for a blank query.
- `pub(super) fn path_matches(path: &str, query: &str) -> bool` — whether the folder `path` matches `query`, ignoring case: only where a folder name, or a word in one, starts with it, or anywhere for a query that holds a separator (`crate::find::word_start`, which the sidebar's filter shares).

## Depends on

- [[Doc Module]] — uses `Row`, `aside`, `detail`, `new`
- [[Doc]] — uses `Doc`, `heading`, `lead`, `new`
- [[Agents Off Module]] — uses `blocking`, `covering`, `normalize`
- [[Find Module]] — uses `word_start`
- [[Kept (live)]] — uses `Kept`
- [[Project]] — uses `Project`

## Used by

- [[codelore-app]] — from `home_doc`, `home_matches`, `home_shows_search`, `palette_matches`
- [[Repos Module (app)]] — from `listed`

## Tested by

- `crates/codelore-app/src/live/tests/home.rs`

```sh
cargo test -p codelore-app live::tests::home::
```

## What the tests protect

The tests build Home from made-up projects and read the page it returns.

- Recent projects come first in their order, the rest by name. A recent folder that is no longer registered is left out.
- A search matches a name, or a folder where a word starts. Name hits come first, and there is no limit on the hits.
- The highlight shows only while filtering, and never goes past the last row. A search with no hit says so.
- The open project and worktrees are marked.
- Each state of `Kept` gets its own words, shield and button. A folder kept from above or holding a kept folder offers only the way to Settings.
- Every row can be removed from the list. Missing folders have their own section, hidden while filtering.
- The update and Sync offers appear only when they apply.
- `kept_by` ignores case, lets a parent entry win over the folder's own, and does not treat a name that only begins the same as a match.

The tests do not cover a relative folder, a folder reached through a link, or the drawing of the page and its keys.

## Gotchas

- A parent entry wins over the folder's own entry: removing the own entry would still leave the folder kept. In that case the button sends the user to Settings.
- A kept folder inside the project (`Contains`) is not the project's own entry either, so its shield also leads to Settings and is not filled.
- `kept_by` reads the file system and follows links, so the app calls it when Home's data is refreshed, never while a page is built.
- Home shows the search field only if some project is listed. The app asks the same question before it focuses the field, since an undrawn field would take the keys from everything.
- A missing folder stays on the list until the user removes it. A drive may only be unplugged.

## See also

- [[_index]]
- [[codelore-app]]
