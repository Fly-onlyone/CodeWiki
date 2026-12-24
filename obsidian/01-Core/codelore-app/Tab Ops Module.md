---
tags: [core, codelore-app, module]
---

# Tab Ops Module

> Which tabs stay when some are closed: the logic of the tab menu, kept apart from the view so that it can be tested.

## What it does

When a user closes tabs from the tab menu (Close, Close others, Close to the right, Close to the left, Close all), the app must know which tabs stay and which one shows afterwards. When the user presses Ctrl+Tab or Ctrl+Shift+Tab, it must know which tab comes next or before. This module answers both with pure functions on indexes. It has no UI, so a test can check every case without a window. `AppView::context_items` asks it which menu rows to offer, `AppView::close_tabs` asks it what the result of a close is, and the next and previous tab commands ask it for the tab to switch to.

## Source

- `crates/codelore-app/src/tab_ops.rs` — module `codelore_app::tab_ops`

## How it works

`Close` names the way to close, with the index of the tab the user acted on. `plan(count, active, close)` returns an `Outcome`: `keep`, the indexes of the tabs that stay in their old order, `active`, the shown tab as an index into `keep`, and `active_closed`, true when the shown tab was closed so another tab's page must show.

The active tab after a close follows three rules. If the active tab stays, it stays shown. If `One` closes the active tab, the tab that took its place shows, or the last one. For Others, Right and Left, the tab the user acted on stays and shows.

`offered(count, index)` builds the menu. It tries every `Close` for that tab and keeps those for which `plan` returns something, in the fixed order One, Others, Right, Left, All. So the menu lists only rows that do something.

`step(count, active, forward)` picks the tab for the tab keys: one after `active` when `forward`, one before otherwise, going round from the last tab to the first and back. With no tabs it returns 0. Ctrl+Tab (`NextTab`) goes forward and Ctrl+Shift+Tab (`PrevTab`) goes back.

## Items

- `pub enum Close` — which tabs to close, named by the tab the user acted on.
- `pub fn offered(count: usize, index: usize) -> Vec<Close>` — the ways to close tabs that the menu of the tab at `index`, of `count`, offers: those that close something.
- `pub struct Outcome` — what is left after closing.
- `pub fn step(count: usize, active: usize, forward: bool) -> usize` — the tab next to `active` among `count`, after it when `forward` and before it otherwise, going round from the last to the first and back.
- `pub fn plan(count: usize, active: usize, close: Close) -> Option<Outcome>` — what closing does to `count` tabs of which `active` is shown. `None` when it would close nothing, or the last tab by itself.

## Used by

- [[codelore-app]] — from `ContextCommand`, `close_tabs`, `context_items`, `next_tab`

## Tested by

11 tests inline in `crates/codelore-app/src/tab_ops.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app tab_ops::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/tab_ops.rs` call `plan`, `offered` and `step` with plain numbers, so they hold the promises of the tab menu and the tab keys without a window.

- Closing a tab before the active one leaves the active tab shown, and `keep` holds old indexes in their old order.
- Closing the active tab with `One` shows the tab that took its place, or the last one, and sets `active_closed`.
- The last tab never closes by itself: `One` and `Others` on a single tab give `None`.
- `Others`, `Right` and `Left` keep the tab the user acted on and show it when the active tab was closed. A close that would remove nothing gives `None`.
- `All` keeps nothing, even of one tab, and reports the active tab as closed.
- `offered` lists only rows that do something, in the fixed order, for the first, a middle and the last tab, and for a single tab.
- `step` wraps round in both directions, stays on the one tab when there is one, and returns the first index when there are none.
- An index outside the tab count, or a count of zero, closes nothing.

The index also lists `crates/codelore-app/src/app/tests.rs`, but that file makes no check of closing or stepping through tabs.

Unprotected: the labels from `Close::label`, and the callers `context_items`, `close_tabs`, `next_tab` and `prev_tab`, which turn results into real tab changes. A caller that ignores `active_closed` or reads `active` as an old index would break without any test noticing. The same holds for a key binding that steps in the wrong direction.

## Gotchas

- `plan` returns `None` when nothing would close, when the index is out of range, and when it would close the last tab by itself. With one tab, only `All` is offered.
- `All` keeps nothing, even of one tab. The caller must make a new tab: `AppView::close_tabs` pushes a tab with an empty message page and opens the wiki map in it.
- `keep` holds indexes from before the close, not after. Use `active` as an index into `keep`, not into the old list.
- `active_closed` is how the caller knows to leave the old page. Ignoring it shows a page of a closed tab. `close_tabs` also stops when the open page cannot be left yet (`can_leave`), so a close that would drop the shown tab can do nothing.
- `step` does not check that `active` is below `count`; it only guards the empty case. `plan` does check, and returns `None` for an active tab outside the count.
- The keys are bound in `init_app` in `crates/codelore-app/src/main.rs`: Ctrl+Tab to `NextTab` and Ctrl+Shift+Tab to `PrevTab`. Nothing here ties the two together, so a new binding must pass the right `forward` flag.

## See also

- [[_index]]
- [[codelore-app]]
