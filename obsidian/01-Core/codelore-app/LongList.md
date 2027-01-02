---
tags: [core, codelore-app]
---

# LongList

> `LongList` struct defined in `codelore_app::long_list` with 4 methods.

## Source

- `crates/codelore-app/src/long_list.rs` — definition of `LongList`

## How it works

1. `AppView::content_rows` and `AppView::sidebar_list` in [[codelore-app]] call `new`.

## Items

Declared as `pub struct LongList<T>`.

Members:

- `pub fn new(at: f32, view: Range<f32>) -> Self` — A list that starts at `at` in a longer one, of which `view` is drawn.
- `pub fn push(&mut self, height: f32, keep: bool, build: impl FnOnce(f32, &Range<f32>) -> T)` — the next row, `height` high, which `build` draws when it is in view or when `keep` says to draw it wherever it is. `build` is given where it starts.
- `pub fn finish(mut self) -> Vec<Part<T>>` — public method, returns `Vec<Part<T>>`.

And 1 more private item with no comment.

## Depends on

- [[Long List Module]] — uses `Part`, `view`

## Used by

- [[codelore-app]] — from `content_rows`, `push_note`, `sidebar_list`
- [[Sidebar List Module]] — from `elements`

## Tested by

3 tests inline in `crates/codelore-app/src/long_list.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app long_list::
cargo test -p codelore-app app::tests::
```

## See also

- [[_index]]
- [[Long List Module]]
