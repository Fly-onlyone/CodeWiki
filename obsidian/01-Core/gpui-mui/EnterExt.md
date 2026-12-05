---
tags: [core, gpui-mui]
---

# EnterExt

> Elements that can make an entrance.

## What it does

`EnterExt` is a trait with one method, `enter`, that any styled element can use to make an [[Enter]]: fade in and travel from its start offset into place when it first appears, and again whenever its id changes. It is implemented for every element that is `Styled` and `IntoElement`, so you call `.enter(id, Enter::PAGE)` on it.

## Source

- `crates/gpui-mui/src/motion.rs` — definition of `EnterExt`

## How it works

`enter` builds two animations in a row. The first lasts for the entrance's delay (stretched by `scaled`) and holds the element at progress 0. The second is the spring's own animation. The closure of `with_animations` turns the progress into an offset and opacity with `Enter::at`, and sets the element to relative with `left`, `top` (in design units through `px`) and `opacity`.

## Items

Declared as `pub trait EnterExt: Styled + IntoElement + Sized + 'static`.

Required and provided methods:

- `fn enter(self, id: impl Into<ElementId>, enter: Enter) -> AnimationElement<Self>` — fade and travel into place when the element first appears, and again whenever `id` changes. Under reduced motion the element is simply there.

## Depends on

- [[Enter]] — uses `Enter`, `at`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`
- [[Spring]] — uses `animation`

## Used by

- [[codewiki-app]] — from `check_for_update`, `connect`, `context_menu_view`, `diagram_viewer_view`
- [[Doc View Module]] — from `column`, `draw_row`, `draw_strip`, `render`
- [[Autocomplete Module]] — from `render`
- [[Menu]] — from `render`

## Gotchas

- The animation restarts when the id changes, so a stable id means the entrance plays once. A changing id replays it on every change.
- It sets the element's position to relative, which can matter for layout.
- While waiting through the delay the element is already drawn, fully transparent and at its start offset.

## See also

- [[_index]]
- [[Motion Module (mui)]]
