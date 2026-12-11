---
tags: [core, codewiki-app, module]
---

# Home Module

> Home: the page the app starts on, with every registered project, and what it lists, matches and says of each.

## Source

- `crates/codewiki-app/src/live/home.rs` — module `codewiki_app::live::home`

## How it works

1. `AppView::refresh_agents_off` in [[codewiki-app]] calls `kept_by`. `kept_by` calls `normalize`, then `covering`, then `blocking` (all in [[Agents Off Module]]).
2. `AppView::home_shows_search` in [[codewiki-app]] calls `home_has_search`.
3. `AppView::home_doc` in [[codewiki-app]] calls `home_page`. `home_page` calls `Doc::new` in [[Doc]], then `home_has_search`, then `Row::new` in [[Row]], then `home_matches`, then `by_recency`, then `project_row`, and 1 more. `project_row` calls `Row::new` in [[Row]], then `Aside::new` in [[Doc Module]].
4. `AppView::home_matches` in [[codewiki-app]] calls `home_matches`. `home_matches` calls `by_recency`, then `path_matches`. `path_matches` calls `word_start` in [[Find Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[Row]] — uses `Row`, `aside`, `detail`, `new`
- [[Doc]] — uses `Doc`, `heading`, `lead`, `new`
- [[Doc Module]] — uses `new`, `on`, `text`
- [[Agents Off Module]] — uses `blocking`, `covering`, `normalize`
- [[Find Module]] — uses `word_start`
- [[Kept (live)]] — uses `Kept`
- [[Project]] — uses `Project`

## Used by

- [[Live Module]] — from `a_project_says_how_many_worktrees_it_has_and_an_open_worktree_whose_it_is`, `an_exact_entry_gets_a_short_marker`, `an_exact_entry_under_a_parent_entry_is_kept_by_the_parent`, `home`
- [[codewiki-app]] — from `home_doc`, `home_matches`, `home_shows_search`, `palette_matches`
- [[Repos Module (app)]] — from `listed`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
