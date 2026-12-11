---
tags: [core, codewiki-app, module]
---

# Render Module (app)

> Module `codewiki_app::app::render` defining 2 items, including `window_title` and `title_bar`.

## Source

- `crates/codewiki-app/src/app/render.rs` — module `codewiki_app::app::render`

## How it works

1. `open_main_window` in [[codewiki-app]] calls `title_bar`. `title_bar` calls `window_title`, then `Levels::for_window` in [[Glass Module]], then `indicator_shown` in [[Zoom Module]], then `tinted` in [[Glass Module]], then `label`, then `percent` (both in [[Zoom Module]]).

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(crate) fn window_title(repo: Option<&str>, home: bool) -> String` — the text of the title bar: the app's name, and the open repository's while a page of it is shown. Home lists every repository and belongs to none, so there the name alone.
- `pub(crate) fn title_bar(app: &Entity<AppView>, window: &mut Window, cx: &mut App) -> AnyElement` — the window's title bar. The shell draws it, not the app's view: the buttons of a title bar that is part of a cached view stop answering (see `backdrop`).

## Depends on

- [[Glass Module]] — uses `chrome`, `for_window`, `tinted`
- [[Zoom Module]] — uses `indicator_shown`, `label`, `percent`
- [[codewiki-app]] — uses `AppView`
- [[cw-core]] — uses `APP_NAME`
- [[Icons Module]] — uses `LOGO`

## Used by

- [[codewiki-app]] — from `open_main_window`
- [[App Module]] — from `the_title_names_the_repository_except_on_home`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
