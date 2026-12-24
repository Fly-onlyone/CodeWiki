---
tags: [core, codelore-app, module]
---

# Render Module (app)

> Module `codelore_app::app::render` defining 2 items, including `window_title` and `title_bar`.

## What it does

This file draws every frame of the app's window. It lays out the body (sidebar, toolbar, tabs, page, details pane), stacks the popup layers over it, and draws the window's title bar. It also does the small jobs that must happen just before and just after a frame is built.

## Source

- `crates/codelore-app/src/app/render.rs` — module `codelore_app::app::render`

## How it works

`render` runs once per frame. `start_frame` comes first. It picks the diagram palette from the theme and prepares the page again when the palette or diagram scale changed. It settles the focus, so that a closed layer or a left Home search field does not keep the keys. It lets Home's search take the focus once it is drawn. It also carries out start arguments.

`sync_frame` then lets the views read what they need: settings fields, the note's view, find, the outline, the zoom, the glass levels and the panes' slide. A zoom change closes every menu, since menus hang from where their button was. It also decides `details_make_way`: on the review page, when the details pane would leave the open proposal too little room, the details step aside, though the user's choice to show them is kept. From that it works out `pane_width`.

The palette, theme menu, recent menu and diagram viewer each use a `Presence`, so they stay drawn while they fade out.

`body` builds the layout. `fills_window` is true for Home, settings and the messages shown before the notes loaded: no sidebar, toolbar, tabs or details, only the busy bar and reconnect banner. Home has the way into settings at its foot. Other pages get sliding side panes, with the toolbar, busy line, tab strip (only when tabs are on), banner and page between them.

The root gets the app's `shortcuts`, and `root_keys` handles Escape, Up and Down. `finish_frame` scrolls to a note to reveal and clears the shell's slots this frame did not use.

`title_bar` is drawn by the shell, not by the view. It shows the logo, `window_title` and, after a zoom change, a zoom chip.

## Items

- `pub(crate) fn window_title(repo: Option<&str>, home: bool) -> String` — the text of the title bar: the app's name, and the open repository's while a page of it is shown. Home lists every repository and belongs to none, so there the name alone.
- `pub(crate) fn title_bar(app: &Entity<AppView>, window: &mut Window, cx: &mut App) -> AnyElement` — the window's title bar. The shell draws it, not the app's view: the buttons of a title bar that is part of a cached view stop answering (see `backdrop`).

## Depends on

- [[Glass Module]] — uses `chrome`, `for_window`, `tinted`
- [[Zoom Module]] — uses `indicator_shown`, `label`, `percent`
- [[cl-core]] — uses `APP_NAME`
- [[codelore-app]] — uses `AppView`
- [[Icons Module]] — uses `LOGO`

## Used by

- [[codelore-app]] — from `open_main_window`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

`crates/codelore-app/src/app/tests.rs` calls one function of this file, `window_title`, and holds the text of the title bar: the app's name with the open repository's while a page of it is shown, and the name alone on Home or with no repository open.

The same file also checks rules that a frame relies on but that live elsewhere: when the keys leave Home's search field, when that field may take the focus, and when a waiting request to edit a note is due.

Unprotected: everything that draws. No test builds a frame, so `body`, `fills_window`, `title_bar`, the order of `start_frame` and `sync_frame`, the Escape, Up and Down handling in `root_keys`, and the clearing of the shell's slots in `finish_frame` could all break without a test noticing.

## Gotchas

- The title bar must not be part of the cached view: its buttons stop answering there. The shell draws it.
- A press on the title bar suppresses text selection and takes no keyboard focus. Windows keeps the release of a window-drag press, so the page's selection would otherwise never end.
- Notifies made while a frame is built ask for no frame. `start_frame` calls `notify_after_draw` when a start argument ran, or nothing would move until the next input.
- A pane keeps its width inside a frame that narrows, so its text does not wrap anew while it slides; a hidden pane at rest is not built.
- The details pane can be hidden by the layout while `details_open` stays true, so `details_shown` is the truth about what is on screen.
- The logo's ring is drawn only when the theme is not dark.

## See also

- [[_index]]
- [[codelore-app]]
