---
tags: [core, codelore-app, module]
---

# Search Module (app)

> The part of the app view that handles the two search fields: the one in the title area, which lists hits as you type, and the one on Home, which filters the list of projects.

## What it does

The part of the app view that handles the two search fields: the one in the title area, which lists hits as you type, and the one on Home, which filters the list of projects. It also runs a full search and shows the hits as a generated page.

## Source

- `crates/codelore-app/src/app/search.rs` — module `codelore_app::app::search`

## How it works

`suggest` runs when the search field's text changes. It trims the text, clears the list if the text is empty or an update is installing, and otherwise starts a task. The task waits for `suggest::PAUSE`, asks the backend for a text search with a small limit, and shows the hits only if the field still holds the same text. A successful answer also calls `backend_answered`. A failed lookup only closes the list; it logs a debug line without the query. A newer keystroke replaces the task before it, so only the latest hits show. `choose_suggestion` closes the list and runs the action of the chosen row.

`suggestions_view` builds the `Listbox` under the field while the list is open and the palette is not. The list is as wide as the bounds it is given, so the code widens the field's bounds to at least `SUGGESTIONS_MIN_WIDTH` (320 design units); the list then grows to the right of a narrow field. Hits come in groups, each row with an icon, a label, an optional code mark and a secondary detail. `suggest::fit` picks how many rows of each group fit the window's height, and `set_shown` tells `Suggestions` how many rows are drawn, so the keys stay on visible rows.

`run_search` sends the query with a limit of 40 and opens the answer as a page titled `Search: <query>`. Home's search is separate: `home_matches` filters the projects Home lists, `home_search_key` moves the highlight with Up and Down and empties the field on Escape, and `open_highlighted_recent` opens the highlighted project.

## Items

- `const SUGGESTIONS_MIN_WIDTH: f32` — the narrowest the search field's suggestions get, in design units, where the window has the room: as narrow as the field, they cut the sentence of a note after a few words.
- `const SUGGESTIONS_MARGIN: f32` — what a window narrower than that leaves beside them.

## Used by

- [[codelore-app]] — from `suggestions_view`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file reaches this module in the dependency graph, but none of its checks is about searching. The one check about the search field there is about its placeholder, which another module sets.

So these could break without this file noticing: waiting for typing to pause, dropping a late answer, the quiet handling of a failed lookup, the minimum width of the suggestion list, giving the list only the rows that fit, the keys on Home's search, opening the highlighted project, and the page of a full search.

## Gotchas

- The minimum width exists because in a narrow window the suggestions were as narrow as the field. Whole titles were cut short and two rows that began with the same words, such as "CI Workflow", looked alike.
- The list holds its rows to a share of the window and cuts the one that crosses its edge, so the app gives it only the rows that fit whole. If `set_shown` is not updated each frame, the arrow keys can reach a row nobody sees.
- A late answer is dropped when the field's text has changed, so a slow lookup never shows hits of old text.
- Home's keys only act while the field holds text: Up and Down need text, and Escape needs a non-empty field, so with an empty field they are left to other handlers.
- The highlight index is kept in range with `min` on the number of matches, so a shrinking list never points past its end.
- The suggestion lookup logs a failure without the query, so what a user typed never reaches the log.

## See also

- [[_index]]
- [[codelore-app]]
