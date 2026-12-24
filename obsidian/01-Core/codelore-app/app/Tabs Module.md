---
tags: [core, codelore-app, module]
---

# Tabs Module

> Module `codelore_app::app::tabs` defining 8 items, including `HomeOpening`, `Adrift`, and `focus_leaves_home`.

## What it does

This file keeps the app's pages and tabs. It sets which page is shown, remembers back history, switches between tabs, and draws the tab strip under the toolbar. It also takes the keyboard focus back when what had it is no longer on screen, and logs once per page that the page was drawn with its data, which tests and scripts read as a ready signal.

## Source

- `crates/codelore-app/src/app/tabs.rs` — module `codelore_app::app::tabs`

## How it works

The active tab's page and history live in the view itself. `stash_tab` copies them into the tab, and `load_tab` copies the next tab's page back and calls `show_page`. It also says whether that tab's note must load again, and then `activate_tab` and `close_tabs` reload it. `activate_tab` and `push_tab` refuse when `can_leave` says no, as with an unsaved edit. `new_tab` does nothing when tabs are turned off; a blank page opens Home in the new tab. `show_in_new_tab` switches to the tab that already shows the note instead of adding one. `close_tabs` asks [[Tab Ops Module]] (`tab_ops::plan`) what remains; closing every tab leaves one, on the wiki map. `next_tab` and `prev_tab` ask `tab_ops::step` for the neighbour.

`set_page` swaps the page. It does nothing while a late run result is applied (`hold_page`, see [[Connect Module]]), or when `can_leave` says no. When asked it pushes the old page on a history capped at 50, skipping message and notice pages. `show_page` then resets what belongs to the page, such as the error, outline glide, details scroll, diagram viewer, fence nonce, Home's search and the recent menu. It reads the auto explain switch or who decides proposals for the pages that show them, opens the note's folder in the sidebar and calls `prepare_page`.

When the focus is lost, `focus_lost` waits some frames for a field still to be drawn; `follow_adrift_focus` looks again before each frame and `focus_adrift` decides.

`tab_bar` draws the strip. Each tab has a `key` that stays with it when others close. A click selects, a secondary click opens the tab's menu, and the close button has `tab_stop(false)`, since the strip is one tab stop. A plus button opens a new tab.

`announce_page` logs once per page, and waits while work or a start argument is about to change it.

## Items

- `pub(crate) fn focus_leaves_home(on_home: bool, home_search_focused: bool) -> bool` — whether the focus must go back to the app's view before a frame: Home is not on show and its search field, which only Home draws, still has it.
- `pub(crate) enum HomeOpening` — home on its way to be ready to type in: its search field takes the focus.
- `pub(crate) const FRAMES_ADRIFT: u8` — for how many frames what has the focus may stay undrawn. A field takes the focus in the frame that opens it and is drawn a frame or two later: the page is laid out first and drawn by a view of its own, and the sidebar's filter slides in from nothing.
- `pub(crate) const FRAMES_LEFT: u8` — the same for what was drawn until now: one more frame, for a page that is drawn again. A shortcut pressed right after Enter on a link got lost in a longer one.
- `pub(crate) enum Adrift` — what becomes of a focus that was on nothing drawn.
- `pub(crate) fn focus_adrift(held: bool, drawn: bool, frames: u8) -> Adrift` — judge a focus that was on nothing drawn, `frames` before it is given up: whether it is still where it was (`held`) and whether that is drawn now.
- `pub(crate) fn page_title(page: &Page) -> String` — short name for a tab.
- `pub(crate) fn zone_label(zone: &str) -> String` — `01-Core` -> `Core`.

## Depends on

- [[codelore-app]] — uses `Page`, `note_label`

## Used by

- [[codelore-app]] — from `AppView`, `focus_lost`, `follow_adrift_focus`, `palette_matches`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

`crates/codelore-app/src/app/tests.rs` tests the small focus rules of this file, as plain values with no window:

- The keys leave Home's search field once Home is no longer on show, and stay there while it is.
- Home's search field takes the focus when Home is opened, unless the command palette is open. When the field comes late, it takes the focus only if the app itself still has it. Once it had its turn, the focus is the user's.
- A focus on something not drawn yet is waited for. It is given up once it moves or is drawn, and it goes back to the app only after all the frames are over.

Unprotected: everything that changes pages and tabs. No test calls `set_page`, `show_page`, `stash_tab`, `load_tab`, `activate_tab`, `push_tab`, `show_in_new_tab` or `close_tabs`, so the history cap, the refusal to leave an unsaved edit and the reload of a tab's note are unchecked. `announce_page`, `tab_bar`, `page_title` and `zone_label` have no test in that file either. The arithmetic of closing and stepping is tested in [[Tab Ops Module]], not here.

## Gotchas

- Every `show_page` bumps `page_serial`, which tells pages apart for the ready log. A change of page that skips `show_page` leaves stale state.
- The fence nonce changes on each `show_page`. Anything holding the old one will see the app's fences as plain code.
- `tab_page` must be used for any tab but the active one, because the active page is in the view, not in the tab.
- A focus on something not drawn takes no shortcut until the app takes it back. A field that was never drawn gets `FRAMES_ADRIFT` frames, one that left with its page only `FRAMES_LEFT`.
- The tab strip's close buttons show only when more than one tab exists.
- Tabs are found by their `key`, not by their place, in the tab bar.
- A message or notice page is never pushed on the back history, and its tab is titled `CodeLore`.

## See also

- [[_index]]
- [[codelore-app]]
