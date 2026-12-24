---
tags: [core, codelore-app, module]
---

# Entrances Module

> How the app's pages and their parts come in: the rise of a page, the staggered cascade of its cards and the slide of the rows of a list.

## What it does

This module holds the app's own choices for how things appear: how far a page rises, how far a card or a row travels, and how long each item of a group waits for the one before. The motion engine itself, the springs and the `Enter` type, comes from the `gpui-mui` crate (GPUI MUI 0.3, which builds on GPUI Kinetic 0.2) and is reached as `mui::motion`. Here the app only names its numbers and gives `Enter` three presets through the `AppEntrances` trait: `Enter::page()`, `Enter::card(index)` and `Enter::row(index)`. [[Doc View Module]] and the app's own page frame call them when they draw.

## Source

- `crates/codelore-app/src/entrances.rs` — module `codelore_app::entrances`

## How it works

The distances are written in design units. Each preset turns them into pixels with the zoom's `px` at the moment it is called, so the same preset gives a longer travel at 200% than at 100%.

`page` is a rise of `PAGE_RISE` on the `PAGE` spring, with no delay. `card(index)` is a rise of `CARD_RISE` on the crate's `SNAPPY` spring, started `CARD_STAGGER` later for each step of the index. `row(index)` is a slide in from the left by `ROW_SLIDE`, also on `SNAPPY`, with the shorter `ROW_STAGGER` per step.

The delay comes from the crate's `stagger_delay`, which stops counting at `STAGGER_CAP`. Item 12 and item 500 of a list therefore start together, so a long table never makes the reader wait for its end. The callers add the entrance to an element with `.enter(id, preset)`; the id decides when it plays again.

## Items

- `pub const PAGE: Spring` — the spring of a page's rise and of a scroll reveal.
- `pub const PAGE_RISE: f32` — how far a page rises into place, in design units.
- `pub const CARD_RISE: f32` — how far a card of a cascade rises, in design units.
- `pub const ROW_SLIDE: f32` — how far a row of a list slides in from the left, in design units.
- `pub const CARD_STAGGER: Duration` — how much later each card of a cascade starts than the one before.
- `pub const ROW_STAGGER: Duration` — how much later each row of a list starts than the one before.
- `pub const STAGGER_CAP: usize` — how many items of a group are staggered. The ones after it come in together with the last: nobody waits seconds for the end of a long list.
- `pub trait AppEntrances` — the entrances of the app's pages.

## Used by

- [[codelore-app]] — from `card`, `page`, `row`
- [[Doc View Module]] — from `column`, `draw_strip`
- [[Table Module]] — from `table_row`

## Tested by

5 tests inline in `crates/codelore-app/src/entrances.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app entrances::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

The tests that check this module are unit tests inside `crates/codelore-app/src/entrances.rs`. They run without a window. They hold the numbers of each preset: a page rises 30 units on its own spring with no delay, a card rises 40 and a row slides 20 from the left, both on `SNAPPY`. They check that every item waits one step more than the one before, that a very long list never waits more than the cap allows, and that the travel follows the zoom factor (twice as far at 200%), which they read through `crate::zoom`.

The files `crates/codelore-app/src/app/tests.rs` and `crates/codelore-app/src/doc_view/tests.rs` are listed as reaching this code, but they assert nothing about entrances.

The playing of an entrance is unprotected: no test draws a page, checks that a caller uses the right preset, or checks the spring's feel. Changing `STAGGER_CAP` or a distance is caught; changing which element gets an entrance is not.

## Gotchas

- Build an entrance when you draw. It holds pixels at the zoom of that moment, so a stored one is wrong after a zoom change.
- `Enter::dialog()` and `Enter::toast()` are not here. They are functions of the crate, used by the palette, the diagram viewer and the toasts. Only page, card and row are the app's.
- `AppEntrances` must be in scope (`use ... as _`) for `Enter::page()` to resolve.
- The motion speed setting (`CODELORE_MOTION_SCALE`) stretches these entrances through the crate; nothing here reads it.
- In the doc view only the first strips (fewer than `STAGGER_CAP`) get a card entrance, and only the title, whole blocks and a long table's head. Table rows make their own, quicker entrance. `column` does the same for the first blocks of a settings page, shifted by one for its title (the title takes card 0, so the block at index `n` gets card `n + 1`).

## See also

- [[_index]]
- [[codelore-app]]
