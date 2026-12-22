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

`render` runs once per frame in this order. `start_frame` picks the diagram palette from the theme and redraws diagram pages when the palette or scale changed. It returns focus to the app when a layer closed, or when Home was left with its search field still focused, and carries out start arguments such as a palette query, an edit or a command. `sync_frame` then lets the views read what they need: the settings, the note's view, find, the outline, the zoom, the glass levels and the panes' slide. A zoom change closes every menu, since menus hang from where their button was.

`sync_frame` also decides `details_make_way`: on the review page, when the details pane would leave the open proposal too little room, the details step aside, though the user's choice to show them is kept. From that it works out `pane_width`, the centre pane's width.

The layers (palette, theme menu, recent menu, diagram viewer) each use a `Presence` so they stay drawn while they fade out. The settings select list, the context menu, the search suggestions and the toasts are drawn when they are open. `body` builds the layout. `fills_window` is true for Home, settings and the early messages: they have no sidebar, toolbar or tabs, but keep the busy bar and the reconnect banner. Other pages get a sidebar and details pane that slide, with the toolbar, busy line, tabs, banner and page between them.

The root gets the app's `shortcuts`. `root_keys` handles Escape, Up and Down for whichever layer is on top. `finish_frame` clears the shell's slots for a page, margins or pane that this frame did not place.

`title_bar` is drawn by the shell, not by the view. It shows the logo, `window_title` and a zoom chip.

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
- [[App Module]] — from `the_title_names_the_repository_except_on_home`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- The title bar must not be part of the cached view: its buttons stop answering there. The shell draws it.
- A press on the title bar suppresses text selection. Windows keeps the release of a window-drag press, so the page's selection would otherwise never end.
- Notifies made while a frame is built ask for no frame. `start_frame` calls `notify_after_draw` when a start argument ran, or nothing would move until the next input.
- A pane keeps its width inside a frame that narrows, so its text does not wrap anew while it slides; a hidden pane at rest is not built.
- The details pane can be hidden by the layout while `details_open` stays true, so `details_shown` is the truth about what is on screen.
- The logo's ring is drawn only when the theme is not dark.
- The tests only cover `window_title`: the repository name appears except on Home.

## See also

- [[_index]]
- [[codelore-app]]
