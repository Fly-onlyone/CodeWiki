---
tags: [core, codelore-app, module]
---

# Settings Layout Module

> The measures of the Settings page that are a matter of taste.

## What it does

This file holds the sizes of the Settings page that are chosen by eye. Sizes copied from Material UI belong to the `gpui-mui` crate, beside their component. That crate now has its own repository and is published on crates.io. The numbers here have no source to copy: the width of the category list, how a setting's row is split, the room around the entry button. Keeping them in one place means they can be tuned together.

## Source

- `crates/codelore-app/src/settings_layout.rs` — module `codelore_app::settings_layout`

## How it works

The file is only constants, all in design units that the app's zoom turns into pixels. Two functions of the page frame in `crates/codelore-app/src/settings_view/frame.rs` use them. `AppView::settings_categories` builds the category list from the list width, the header height and the list padding. `AppView::settings_frame` sets the pane's padding and caps the page at the pane measure (the measure plus the padding on both sides). It also works out how much room a table on the page has: the window's width, divided by the zoom, less the category list, twice the pane padding and a card's border of 2, clamped between 0 and the pane measure. That room goes to `doc_view::column`, so a wider table scrolls sideways.

Each setting row (`row` in [[Doc View Module]]) is a label column, a gap and a control column, from the label width, row gap and control width. A value that fills its side never gets less than `FILL_MIN`. The row spacing separates rows inside one card. The entry padding spaces the Settings button at the foot of the sidebar and of Home (`settings_entry`).

## Items

- `pub const CATEGORY_LIST_WIDTH: f32` — the list of categories at the left of the page.
- `pub const CATEGORY_LIST_PADDING: f32` — room around the list's rows, and above its first one.
- `pub const HEADER_HEIGHT: f32` — the line with the Back button and the word "Settings", above the list.
- `pub const PANE_PADDING: f32` — room around a category's page, and the widest the page gets.
- `pub const PANE_MEASURE: f32` — public constant; used by `AppView::settings_frame`.
- `pub const LABEL_WIDTH: f32` — A row of one setting: its name and help at the left, its control at the right, and the room between the two. The name and help take what the control leaves and never less than `LABEL_WIDTH`; below that, the control moves under them.
- `pub const CONTROL_WIDTH: f32` — public constant; used by `row`.
- `pub const FILL_MIN: f32` — the least a value that fills its side gets, such as a version with its button or a folder. Below it the value moves under the name, where it has the whole row; without a floor it took what the name left, a few pixels in a narrow pane, and broke one character a line.
- `pub const ROW_GAP: f32` — public constant; used by `row`.
- `pub const ROW_SPACING: f32` — between the rows of one card.
- `pub const ENTRY_PADDING: f32` — the "Settings" button at the foot of the sidebar and of Home: the room around it.

## Used by

- [[codelore-app]] — from `settings_categories`, `settings_entry`, `settings_frame`
- [[Controls Module]] — from `row`

## Tested by

- `crates/codelore-app/src/doc_view/tests.rs`

```sh
cargo test -p codelore-app doc_view::tests::
```

## What the tests protect

I found no test that checks a value of this module. The listed test file, that of the page builder, checks how tables split into strips, how wide their columns stay, how rows are told apart and where a page stays after a live update. None of it reads these constants.

So a changed width or padding, a row that no longer fits its pane, or a room for tables computed wrongly would break no test. These are judged by eye, on screen.

## Gotchas

- Label width (240), row gap (24) and control width (360) add up to 624, which fits in the 760 measure with room for the page padding. Change one and check the others.
- A value that has a source in Material UI belongs in the `gpui-mui` crate, not here.
- The room for tables is computed in `settings_frame` from the window width, so it follows the zoom. The 2 taken off for a card's border is written in that function, not here: a change to the card's border needs a change there too.
- `CATEGORY_LIST_PADDING` is used at the sides and below the rows of the category list; the code gives no room above the first row, although the constant's comment says so.

## See also

- [[_index]]
- [[codelore-app]]
