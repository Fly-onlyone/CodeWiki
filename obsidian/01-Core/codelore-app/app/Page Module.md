---
tags: [core, codelore-app, module]
---

# Page Module

> This file draws the app's centre pane: whatever page is open, other than the graph and the settings.

## What it does

This file draws the app's centre pane: whatever page is open, other than the graph and the settings. A note shows as Markdown with its diagrams and its illustration. Generated pages, Home, the waiting list, messages and proposal reviews are drawn from their own models. It also fits the page to the glass backdrop, and opens the graph page.

## Source

- `crates/codelore-app/src/app/page.rs` — module `codelore_app::app::page`

## How it works

`page_view` shows the editor when editing, and otherwise `viewer`. `viewer` stacks the error alert and the agent notice above the page. The find card floats over the page's top right corner, only on a note.

`page_content` builds the page. For a note it makes a `TextView` with two block parsers: a fence carrying this page's nonce becomes a diagram block, or an illustration block. Any other fence stays the note's own code, so a note cannot fake an app block. The illustration is a block of the note, so it keeps the column and scrolls with the text. The result is wrapped in a page-in animation keyed on the page serial, so it plays once per page.

Generated pages go through `doc_element`: the shell draws them and this view only leaves an empty place that reports its bounds. `reading_measure` gives a note the narrow prose width and every other page the wide one. `reading_side` uses it to size the clear margins at each side, or none when the backdrop is off, the page has no centred column, or the pane is too narrow. `on_reading_glass` and `sky_behind` report where margins and side panes are, so the sky shows through.

`open_graph` asks the backend for the graph, or builds a synthetic one in stress mode.

## Items

- `pub(crate) fn reading_measure(page: &Page) -> f32` — the widest a line of `page` runs.

## Depends on

- [[Reading Module]] — uses `NOTE_MEASURE`, `WIDE_MEASURE`
- [[codelore-app]] — uses `Page`

## Used by

- [[codelore-app]] — from `page_content`, `reading_side`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file reaches this module in the dependency graph, but none of its checks is about the centre pane. Nothing there draws a page or calls `reading_measure`.

So these could break without this file noticing: which width a note and other pages get, when the page has clear margins, the floating find card appearing only on a note, the rule that only a fence with the page's nonce becomes a diagram or an illustration, the hand-off of generated pages to the shell, and opening the graph.

## Gotchas

- The fence nonce is made per page in `show_page`. A new value here would leave the app's own fences as plain code.
- A new view per page resets scroll position and selection, so `sync_reader` must give the note its view before the frame is drawn.
- A note with no reader yet draws an empty box.
- Drawing a generated page here only sets a place; the page is updated through `DocPage::show`, so a redraw of this view does not redraw the page.
- `CODELORE_GRAPH_STRESS` (read by `stress_nodes`) makes `open_graph` build synthetic data instead of asking the backend.

## See also

- [[_index]]
- [[codelore-app]]
