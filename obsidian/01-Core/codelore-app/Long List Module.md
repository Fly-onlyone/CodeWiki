---
tags: [core, codelore-app, module]
---

# Long List Module

> The rows of a long list that are drawn: those in view and a little around them.

## What it does

What is left out above and below takes its room as a gap, so the scroll bar and the place of each row are those of the whole list. A wiki has thousands of notes, and each row drawn costs time in every frame, in view or not.

Heights are in design units (`zoom::px`).

## Source

- `crates/codelore-app/src/long_list.rs` — module `codelore_app::long_list`

## How it works

1. `AppView::sidebar_list` in [[codelore-app]] calls `view`.

## Items

- `pub enum Part<T>` — what stands in the list, in order.
- [[LongList]] — struct
- `pub fn view(offset: f32, shown: f32, height: f32) -> Range<f32>` — the stretch of a list `height` high to draw while a window of it, `shown` high, is scrolled `offset` down: the part in view and as much again above and below. An offset past the end, of a list that has just become shorter, counts as the end: the list is scrolled there when it is laid out, after its rows are chosen.

## Used by

- [[LongList]] — from `LongList`, `finish`, `new`
- [[codelore-app]] — from `sidebar_list`

## Tested by

3 tests inline in `crates/codelore-app/src/long_list.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app long_list::
cargo test -p codelore-app app::tests::
```

## See also

- [[_index]]
- [[codelore-app]]
