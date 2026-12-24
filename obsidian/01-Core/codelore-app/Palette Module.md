---
tags: [core, codelore-app, module]
---

# Palette Module

> The command palette's entries and matching.

## What it does

This module is the data and the matching of the command palette, the Ctrl+K box that lets a user type a command, a note, a theme or a repository. It has no UI. It defines what each entry does (`Command`), what an entry looks like (`Entry`), the fixed list of commands (`actions`), the search over a list of entries (`filter`) and how many rows fit in a window (`rows_that_fit`). The app view draws the box and runs the chosen command.

## Source

- `crates/codelore-app/src/palette.rs` — module `codelore_app::palette`

## How it works

`AppView::palette_matches` in [[codelore-app]] builds the full list. It starts with `actions`, which returns the fixed commands in the order shown for an empty query: Home, Sync, Review, the analysis pages, the waiting notes, themes, settings, tabs, the two panes, the sidebar commands, Find in note, zoom, Open folder, updates, logs and Quit CodeLore. Then come animation choices, one entry per [[MotionPref]], and one `Settings: <name>` entry per [[Category]], so typing a category name leads there. The app adds more entries of its own, such as notes, themes and repositories, and the command from `agents_entry`.

`agents_entry` looks at how the open project stands against the folders kept from coding agents. It offers `Keep agents out of this project` when nothing covers the project, and `Let agents into this project` when an entry for exactly its folder does. It returns nothing when a parent folder covers it or when it holds an entry. Those are changed in Settings.

`filter` splits the query into words and keeps entries whose label contains every word. `rank` scores each one. A match at the start of the label wins over a match at the start of a word, which wins over a match inside a word. A match nearer the start also scores better. The lowest score comes first, and ties keep the order of the list. An empty query returns the first entries as they are, with no search entry.

`rows_that_fit` gives the `limit` for `filter`. It takes the window height, subtracts the space above the frame, the field, the list padding and a bottom margin, and divides by the row height. Only whole rows count, at least one, at most the cap.

## Items

- `pub const TOP: f32` — the space above the palette's frame, in design units.
- `pub const FIELD: f32` — the height of the palette's text field with the space around it.
- `const LIST_PADDING: f32` — the space under the list's last row (`pb_2`).
- `const BOTTOM_MARGIN: f32` — the space kept free under the frame, so it does not touch the window's edge.
- `pub enum Command` — what running a palette entry does.
- `pub struct Entry` — public struct; used by `AppView::palette_matches`, `actions`, `agents_entry`, `filter`.
- `pub fn agents_entry(kept: &crate::live::Kept) -> Option<Entry>` — the command that changes the list for the open project, judged by its registered folder. None when a parent entry covers it, or when it holds an entry: those are changed in Settings.
- `pub fn actions() -> Vec<Entry>` — the fixed commands, in the order shown for an empty query.
- `fn rank(label: &str, words: &[String]) -> Option<usize>` — how well `label` matches the query words; lower is better, `None` is no match. Every word must occur. A match at the start of the label beats a match at the start of a word, which beats a match inside a word.
- `pub fn filter(entries: &[Entry], query: &str, limit: usize) -> Vec<Entry>` — entries matching `query`, best first, at most `limit`. Ties keep the order of `entries`. A non-empty query always ends with a full-text search entry, so Enter does something even when nothing matches.
- `pub fn rows_that_fit(window_height: f32, cap: usize) -> usize` — how many rows the palette lists in a window `window_height` high, of at most `cap`: only whole rows below `TOP`, the field and the padding, so that the frame ends inside the window. At least one, in a window too low for it. `ROW_HEIGHT` is gpui-mui's `list.rs` row height, the one `ListItemButton` draws.

## Depends on

- [[MotionPref]] — uses `ALL`, `MotionPref`
- [[Category]] — uses `ALL`, `Category`
- [[Kept (live)]] — uses `Kept`

## Used by

- [[codelore-app]] — from `AppView`, `palette_matches`, `palette_rows`, `palette_view`
- [[Repos Module (app)]] — from `startup_command`
- [[Icons Module]] — from `for_command`

## Tested by

12 tests inline in `crates/codelore-app/src/palette.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app palette::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/palette.rs` hold the matching rules and the promises of the fixed command list.

- Matching: a match at the start of the label beats a match at the start of a word, which beats a match inside a word, and case does not matter. Every word of the query must occur. A non-empty query always ends with the search entry, even when nothing else matches, and that entry takes one slot of the limit. A blank query returns the first entries in order with no search entry.
- The fixed list: labels are unique. Each settings category has its own entry. Several commands are found first by typing a word of their label: logs, waiting notes, the folder commands, filter notes, find in note and the three zoom commands.
- `agents_entry` offers to keep agents out of an open project or to let them into an excluded one, and nothing when a parent folder covers the project or the project holds an entry.
- The palette lists only whole rows: the frame ends inside the window at 600 high, a very low window still gets one row, and a tall one is held to the cap.

The app tests in `crates/codelore-app/src/app/tests.rs` add one link to this module: a start argument such as `hotspots:` or `health:` maps to the matching `Command`, and an unknown view name maps to none.

Unprotected: the list that the app builds around `actions` (notes, themes, repositories, the state-bound commands such as reconnect and update), `run_command`, and the icons. Ties in the ranking are not checked.

## Gotchas

- A non-empty query always ends with a `Search for` entry. It takes one slot of `limit`, so at most `limit` minus one matches show. This makes Enter do something even with no match.
- Every word of the query must occur in the label. Matching ignores case.
- Labels of the fixed commands must be unique. A test checks this.
- `rows_that_fit` copies the measures of the drawn frame (`TOP`, `FIELD`, the padding and `ROW_HEIGHT`). If the frame's look changes, these must change with it, or the frame runs past the window.
- `FilterNotes`, `FindInNote`, `CollapseFolders` and `ExpandFolders` are fixed commands, so they always show. The app decides what they do when no note or no sidebar is on screen.
- Some commands are listed only in some states: `Reconnect` only while the backend is unreachable, `InstallUpdate` only when there is an update, `Autostart` only for an installed copy. The code that adds them lives in the app view, not here.
- Adding a `Command` also needs a match arm in the app's `run_command` and, for an icon, in the [[Icons Module]].

## See also

- [[_index]]
- [[codelore-app]]
