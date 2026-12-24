---
tags: [core, codelore-app, module]
---

# Reading Module

> Typography of the reading pane.

## What it does

Sets the type of the reading pane. Most of what the app shows is long Markdown, so this module gives it a bounded line length, open line spacing, a clear heading scale, and code and tables that stand apart from prose. It also decides how a link looks under the pointer.

Notes are drawn by gpui-kit's base `TextView`, whose style can color a heading. The component wrapper cannot, so the whole style is built here: headings, list markers, inline code, code blocks, table heads and quotes take the theme's hues.

## Source

- `crates/codelore-app/src/reading.rs` — module `codelore_app::reading`

## How it works

`frame` is the entry point for a note view. It applies `style`, a quote style with a tertiary left border and tint, a line height of 1.65, and side padding from `gutter`. `gutter` centres a column of the given measure in the pane and never goes below 24 px. `NOTE_MEASURE` (680 px) is for notes, `WIDE_MEASURE` (1040 px) for generated pages that are mostly tables. The app also uses `gutter` to size the clear sides of a page, through the [[Glass Module]].

`style` builds a `TextViewStyle`: heading sizes from `heading_scale`, colors for levels 1 to 3 from `heading_hue`, list markers in the link color, tinted code blocks and table heads, cyan inline code, and sideways scrolling for wide tables and for long lines of a code block. A code block's text is set by `code_block_text` to the size of inline code, 0.875 of the body at the current zoom.

The hover look of a link is made here. `link_hover` returns it as a `HighlightStyle`: the link color lifted by the link knob of the app's interaction look, from the GPUI MUI crate (lighter, or darker in a light theme), with a solid underline of the knob's thickness. `sync_link_hover` wraps it in `LinkHoverStyle` and stores it as a global for gpui-base's text view, which lays it, color and underline, over the link under the pointer; the app calls it each render, and it sets the global only when the value changed. [[Doc View Module]] calls `link_hover` directly for its own linked lines.

## Items

- `pub const NOTE_MEASURE: f32` — widest a line of prose may run, in pixels. About 95 characters of the bundled interface font at its default size: longer than a book's line, because notes carry file paths and diagrams as well as prose.
- `pub const WIDE_MEASURE: f32` — measure for generated pages. They are mostly tables, which need the room.
- `const MIN_GUTTER: f32` — space kept on each side of the text however narrow the pane gets.
- `const LINE_HEIGHT: f32` — line height as a multiple of the font size.
- `const CODE_FILL: f32` — share of the primary color in a code block. A table head takes twice as much of the tertiary color.
- `const INLINE_CODE_FILL: f32` — opacity of the link color behind inline code.
- `pub(crate) const QUOTE_FILL: f32` — opacity of the tertiary color laid over a quote. The value was chosen by eye on 2026-11-13, when the fill was the primary color.
- `const CODE_SCALE: f32` — size of the text in a code block as a multiple of the body size: that of inline code, so that code reads the same wherever it stands.
- `fn code_size(body: Pixels) -> Pixels` — the size of a code block's text, given the body size at the current zoom.
- `fn code_block_text(body: Pixels) -> StyleRefinement` — the text of a code block: the size of inline code, which the text view sets to 0.875 of the body (`font_size_scale` of its inline code, in gpui-base's `text` module).
- `fn heading_scale(level: u8) -> f32` — heading size as a multiple of the body size, by level.
- `fn heading_hue(level: u8) -> Option<Hue>` — the hue of a heading. The top three levels each take one of the theme's text colors, which the bundled themes hold to AA; deeper levels keep the body color.
- `pub fn gutter(pane_width: f32, measure: f32) -> f32` — side padding that centres a column of `measure` in a pane `pane_width` wide. It is never less than `MIN_GUTTER`.
- `fn style(cx: &App) -> TextViewStyle` — the text view's whole style: what gpui-component 0.9.1 derives from its theme (`base_text_view_style` in its `text` module), with this pane's spacing folded in as its `text::compat` folds it, and the theme's hues on top.
- `pub fn link_hover(cx: &App) -> HighlightStyle` — how a link under the pointer is drawn, over its look at rest: lighter (darker on a light theme), with a solid underline.
- `pub fn sync_link_hover(cx: &mut App)` — hand `link_hover` to gpui-base, whose text view draws the links of a note. Call while rendering; it sets the global only when it changed.
- `pub fn frame(view: TextView, pane_width: f32, measure: f32, cx: &App) -> TextView` — set `view` for reading in a pane `pane_width` wide, with lines no longer than `measure`.

## Depends on

- [[Glass Module]] — uses `tint`, `tinted_border`
- [[Icons Module]] — uses `Hue`, `color`
- [[Themes Module]] — uses `brand`

## Used by

- [[codelore-app]] — from `edit_view`, `page_content`, `reading_side`, `sync_frame`
- [[Page Module]] — from `reading_measure`
- [[Doc View Module]] — from `render`

## Tested by

5 tests inline in `crates/codelore-app/src/reading.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app reading::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

The tests hold the layout numbers of the pane. A code block's text is as large as inline code (0.875 of the body) at every zoom level and follows the body size. The gutter centres the measure in a wide pane and never drops below the minimum in a narrow one. Heading sizes shrink with depth and never fall under the body size, and the top three heading levels each take a different hue while deeper ones take none.

Not tested: `style`, `frame`, `link_hover` and `sync_link_hover`. They need the app's theme and globals, so the quote look, the table scrolling and the hover look are not checked by any test. The theme tests do check contrast: the text colors that headings and inline code use pass AA on the reading pane, and found text on a quote's fill, at `QUOTE_FILL`, stays readable. The fill values were chosen by eye.

## Gotchas

- `LinkHoverStyle` exists only in the patched copy of gpui-base in `vendor/gpui-base` (see the root NOTICE and the root Cargo.toml patch section). The copy is gpui-base 1.1.0 plus a patch. Upstream can only give the hovered link a color; `LinkHoverStyle` adds the rest, the underline. Without the patch this module does not build.
- `sync_link_hover` must run during render. If it is skipped, a hovered link in a note looks as it does at rest, since `style` sets no hover color of its own.
- Deeper headings (level 4 and below) keep the body color. Only levels 1 to 3 have a hue, and the bundled themes hold those hues to AA contrast.
- The style is whole: a field you do not set here falls back to the text view's default, not to the component theme's.
- The quote fill was picked by eye on 2026-11-13.

## See also

- [[_index]]
- [[codelore-app]]
