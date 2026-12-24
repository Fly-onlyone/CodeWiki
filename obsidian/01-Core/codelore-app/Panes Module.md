---
tags: [core, codelore-app, module]
---

# Panes Module

> The two side panes: whether each is shown.

## What it does

The app has two side panes: the sidebar (the vault's notes, on the left) and the details pane (what is known about the page, on the right). Either can be hidden to give the page more room. This module remembers each choice between runs, one setting per pane, stored through [[Prefs Module]].

## Source

- `crates/codelore-app/src/panes.rs` — module `codelore_app::panes`

## How it works

`store` writes the word shown or hidden to the setting named after the pane (sidebar or details). `load` reads that setting back through `is_open`. The app calls `load` once at start (`AppView::new`) and `store` each time the user toggles a pane (`AppView::toggle_pane`).

## Items

- `const HIDDEN: &str` — what the setting of a hidden pane holds. Anything else, a missing setting included, means the pane is shown.
- `pub enum Pane` — A pane beside the page.
- `fn is_open(stored: Option<&str>) -> bool` — whether a pane whose setting holds `stored` is shown.
- `pub fn load(pane: Pane) -> bool` — whether `pane` was left shown.
- `pub fn store(pane: Pane, open: bool)` — remember whether `pane` is shown.

And 1 more private item with no comment.

## Depends on

- [[Prefs Module]] — uses `read`, `write`

## Used by

- [[codelore-app]] — from `parts`, `toggle_pane`

## Tested by

3 tests inline in `crates/codelore-app/src/panes.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app panes::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/panes.rs` hold the rule that decides whether a stored value hides a pane: shown is the default, and only the word hidden (with whitespace around it trimmed) hides. A missing value, an empty one, `off`, `false`, `0` and `Hidden` with a capital all leave the pane shown, so a damaged or hand-edited settings file cannot make a pane vanish. They also hold that the sidebar and the details pane use different setting names, so hiding one never hides the other.

The app tests in `crates/codelore-app/src/app/tests.rs` check nothing about the panes.

Unprotected: `load` and `store` themselves. No test writes through [[Prefs Module]] and reads back, so a wrong setting file, or a mismatch between the word `store` writes and the word `is_open` expects, would pass the whole round trip unchecked. The toggle in `AppView` is not tested either.

## Gotchas

- Shown is the default. Only the exact word hidden (surrounding whitespace is trimmed) hides a pane. A missing file, an empty file, or text like off, false, 0 or Hidden with a capital H leaves it shown.
- A failed write is ignored by [[Prefs Module]], so a pane can reappear after a restart without any error.

## See also

- [[_index]]
- [[codelore-app]]
