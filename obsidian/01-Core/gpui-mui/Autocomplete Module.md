---
tags: [core, gpui-mui, module]
---

# Autocomplete Module

> `Autocomplete`'s list: the choices that hang under a text field while it is typed in.

## What it does

This module draws the list of choices that hangs under a text field while you type in it, like Material UI's Autocomplete. The app uses it for the search box in the toolbar: [[codewiki-app]] builds a `Listbox` in `AppView::suggestions_view` from the hits of the text typed so far. It lives in the [[gpui-mui]] crate and is reached in the app as `crate::mui::autocomplete`.

It only draws. The owner, here the app's main view, keeps the state: which choices there are, which row is highlighted, and whether the list is open. A `Listbox` is built anew in every frame from that state, as `Choice` rows under `Group` headings, and reports a chosen row by its number through `on_select`.

The sizes follow MUI's `Autocomplete.js`: a paper as wide as the field, at most 40% of the window high, 8 pixels of padding above and below the rows, and a quiet line (by default "No options", set with `empty`) when no group has a choice. Two MUI features are left out: 48 pixel touch rows and sticky group headings.

## Source

- `crates/gpui-mui/src/autocomplete.rs` — module `gpui_mui::autocomplete`

## How it works

`render` walks the groups in order. A group with no choices is skipped. Each group gets a heading from `subheader` in [[List Module]], then one ListItemButton for each choice, numbered across all groups. A choice with a `secondary` line gets a taller two-line row. The number given to `highlighted` draws that row as if the pointer were on it, so the key-driven row looks the same as a hovered one. Real hover and press use the shared strengths from [[Interaction Module]].

The rows sit in a scrolling column. A `Scroll` kept per list remembers which row it last brought into view, and scrolls only when the highlighted row changes, so the user can still scroll by hand while the highlight stays. The scroll handle counts the headings among the column's children, so `render` keeps a second count that includes them.

The column sits on a paper from [[Surfaces Module]] at elevation 8, with the width of `anchor`, the field's bounds. In a dark theme `lift` lays white over the paper, MUI's share for that elevation (about 12%). It lowers the share step by step when a text, such as the quiet second line, would fall under the AA contrast from [[Contrast Module]].

`anchored` hangs the paper 4 pixels under the field's bottom left corner and keeps it 16 pixels inside the window. `deferred` draws it above the page, and it fades and drops in with the menu entrance from [[Motion Module (mui)]].

The field keeps the keyboard focus. The paper stops the press and prevents the default for every press on the list, so a click never moves the focus. A click on a row calls `on_select` with the row's number.

## Items

- `const ELEVATION: usize` — the list is raised as the host's menus are (`Popover.js`: elevation 8). `Autocomplete.js` gives its `Paper` no elevation of its own, so `Paper.js` defaults to 1, and at 1 the list did not stand out from a page of rows like its own: on Home the projects showed cut off right under the suggestions and the two read as one doubled list.
- `fn overlay_alpha(elevation: usize) -> f32` — `styles/getOverlayAlpha.js`: how much white `Paper.js` lays over a raised surface in a dark theme, `4.5 * ln(elevation + 1) + 2` percent. A shadow hardly shows on a dark page, so there the lighter surface is what lifts the list off it: 12% at elevation 8.
- `pub fn lift(surface: Rgb, texts: &[Rgb]) -> f32` — how much white the list's surface takes in a dark theme. `surface` is the opaque color the list would have without the lift, and `texts` are the colors drawn on it (all as sRGB, channels `0.0..=1.0`). The result is the share of white laid over `surface`, from `0.0` (no lift) up to MUI's share for the list's elevation (12% at elevation 8); pass it to `contrast::over(contrast::WHITE, share, surface)` for the lifted color. The share is the largest one in that range, in steps of 0.5 percentage points down from MUI's, at which every text in `texts` that reaches `contrast::AA` on `surface` still reaches it on the lifted surface. So lifting never makes a text that was readable fall under AA: in the worst case the share falls to `0.0`. A text that is under AA on `surface` already is ignored, and does not hold the share down. The quiet second line of a row is the first to hold it down: at MUI's 12% it fell under AA in Everforest Dark.
- `fn rgb(color: Hsla) -> Rgb` — A theme color as the contrast module takes it.
- `const HEIGHT_SHARE: f32` — `Autocomplete.js`, listbox: `maxHeight: '40vh'`.
- `const LIST_PADDING: f32` — `Autocomplete.js`, listbox: `padding: '8px 0'`.
- `const EMPTY_PADDING: (f32, f32)` — `Autocomplete.js`, `noOptions`: `padding: '14px 16px'`.
- `const GAP: f32` — between the field and the list. MUI's popper touches the field; the host's menus hang 4 pixels under theirs, and so does this list.
- `const WINDOW_MARGIN: f32` — `Popover.js`: `marginThreshold = 16`, the least distance to the window's edge, as for the host's menus.
- `type OnIndex = Rc<dyn Fn(usize, &mut Window, &mut App)>` — what a chosen row does: it is given the row's place in the list.
- `pub struct Choice` — one choice.
- `pub struct Group` — choices under one heading.
- `pub struct Listbox` — the list under a field. Rows are counted across the groups, in order.
- `struct Scroll` — the scroll position of a list, and the row it last brought into view.

## Depends on

- [[Contrast Module]] — uses `AA`, `Rgb`, `WHITE`, `over`
- [[ListItemButton]] — uses `new`, `secondary`
- [[List Module]] — uses `subheader`
- [[Scale Module]] — uses `px`
- [[Surfaces Module]] — uses `paper`
- [[Glyph]] — uses `Glyph`
- [[Enter]] — uses `MENU`
- [[EnterExt]] — uses `enter`

## Used by

- [[codewiki-app]] — from `home_suggestions_view`, `suggestions_view`

## Gotchas

- Nothing covers the window behind the list, unlike a menu, which lays a scrim to catch the click that closes it. The field must still take presses while the list is open. So the owner must close the list itself when the field loses the focus.
- A row is chosen on click, not on press. A wrapper's mouse-down handler never fires, because the row's base stops the press there.
- The row numbers that `highlighted` and `on_select` use count rows across groups, skipping empty groups. The owner must count the same way, or the highlighted row and the chosen hit differ.
- `anchor` must be the field's bounds from the last frame. The owner tracks them with `AnchorBounds` and draws no list before the field has been drawn once.
- The dark-theme lift is capped by contrast. A theme whose texts are already hard to read on its popover gets less lift, down to none. A test in the app (`crates/codewiki-app/src/mui.rs`) runs `lift` over every bundled dark theme, because the crate does not ship the themes.
- The list uses the shared strengths of [[Interaction Module]] for hover and press only. Its own `lift` is a different function, for the paper's white overlay, and the found-text wash does not touch it.

## See also

- [[_index]]
- [[gpui-mui]]
