---
tags: [core, codelore-app, module]
---

# Doc View Module

> Draws a `Doc` with the `mui` components.

## What it does

Draws a generated page (a `Doc`: title, lead and blocks such as text, tables, cards, stats, settings rows and buttons) with the `mui` components. `mui` is the app's name for the published `gpui-mui` crate, which `crates/codelore-app/src/mui.rs` re-exports. The module does not decide what a link, row or button does. Each one reports an `Action` to the caller.

The page is its own view, `DocPage`, drawn cached, so a ripple or hover in the window's chrome does not rebuild a long table on every frame (that once cost 40% of a processor core). GPUI reuses a cached view only while no cached view around it is redrawn. The app is itself cached inside the backdrop's shell, so the shell draws the page beside the app, and the app tells it where through a `PageSlot`.

## Source

- `crates/codelore-app/src/doc_view.rs` — module `codelore_app::doc_view`

## How it works

`strips` cuts a page into strips: the title, one strip for each block, and for a table of more than 12 rows (`SPLIT_ROWS`) a head strip plus one strip for each row. `DocPage` hands them to a GPUI `list`, which builds only the strips on screen plus 400 px beyond (`OVERDRAW`). The page rises into place with `Enter::page()`. The first strips (fewer than `STAGGER_CAP`, from [[Entrances Module]]) arrive one after another with `Enter::card(index)`; table rows use the quicker `Enter::row`.

`draw_strip` draws one strip between the page's gutters. The head and every row of a split table compute the same column floors, so the columns line up. When the floors are wider than the room (`scrolls_sideways`), the strips share one scroll handle and the head carries the scrollbar.

`draw` turns one block into elements. Controls report through `on_action`. A stats block becomes a wrapping row of `stat_tile`s. A tile is a flat card: `shadow_none` drops the card's shadow, which would lie over the tile before it. Its figure counts up when it appears.

`show` swaps the page: a new page starts at the top, the same page with new content keeps its scroll place (`kept_top` clamps it). A zoom change re-measures the list.

`column` draws a short page whole with live controls, such as a settings category. Only it has `Controls` for text inputs and selects.

`select_control` draws the closed control of a select. A click asks the owner to open the list with a `SelectRequest`, which carries the select's focus handle, so the owner can give the focus back when the list closes.

`code_block` draws code one line per row, never wrapped, with a sideways scrollbar. `line` turns spans into one wrapping run of text; a line with links becomes a `LinkedLine`. `Search` draws Home's search field from a `SearchSlot`.

## Items

- `pub type OnAction = Rc<dyn Fn(&Action, &mut Window, &mut App)>` — what a link, row or button of a page does when used.
- `pub type Shortcuts = Rc<dyn Fn(Div) -> Div>` — gives the page's root the app's shortcut handlers. The shell draws the page beside the app, so a focused input or button in it is not under the app's root, which is where the shortcuts are handled.
- `pub type OnSelect = Rc<dyn Fn(SelectRequest, &mut Window, &mut App)>` — what a click on a select does: its owner opens the list.
- `pub(crate) const TILE_MIN: f32` — the narrowest a stat tile or a theme card gets before the row wraps.
- `pub struct Controls` — what the blocks that hold live controls need from the view that owns them: the text inputs, and the list of a select. Only a page drawn with `column` has these. The page view, `DocPage`, is drawn by the shell from its cache, which suits a report that is read; a text input and a menu belong to the view that handles their events.
- `pub struct SearchSlot` — the input of a page's `Block::Search`, as Home's. The app owns it and handles its events, and filters the page's list as the text changes. The cached page can hold a text input because the input is a view of its own: what is typed redraws it and the views around it.
- `pub enum SearchKey` — A key typed in a page's search field that acts on its list.
- `pub type OnSearchKey = Rc<dyn Fn(SearchKey, &mut Window, &mut App) -> bool>` — what a key of a page's search field does; see `SearchSlot::on_key`.
- `pub struct SelectRequest` — A select that was clicked: where it is, and what it offers.
- `struct Page` — what every block needs to draw itself.
- `pub struct PageSlot` — where in the window the page goes. The app, which lays the window out, writes it; the shell, which draws the page, reads it.
- `pub fn notify_after_draw(view: EntityId, cx: &mut App)` — ask for `view` to be drawn again, from a place that runs while a frame is being drawn. GPUI wakes the window only for a notify made outside drawing. One made during a frame marks the view and asks for no frame, so the change waited for whatever asked next: the backdrop's drift, or any input. Under reduced motion nothing drifts, and a new page stayed blank until the pointer moved. Deferred, the notify runs once the frame is done, and wakes the window.
- `fn strips(doc: &Doc) -> Vec<Strip>` — the strips of a page, top to bottom.
- `pub struct DocPage` — A generated page as a view of its own, so that it can be drawn cached. The page is a list of strips, and the list builds only the strips on screen. A table of two hundred rows then costs what the thirty in view cost, on every frame of a scroll, a hover or an entrance.
- `fn draw(block: &Block, path: &str, page: &Page, window: &mut Window, cx: &mut App) -> AnyElement` — private function, returns `AnyElement`; called by `column`, `draw_card`, `draw_strip`.
- `draw_card` — A card: its title and chips, then its blocks.
- `fn draw_list(items: &[Vec<Span>], ordered: bool, path: &str, page: &Page, cx: &App) -> AnyElement` — A list, numbered when `ordered`, else with bullets.
- `column` — A short page drawn whole, with live controls: a category of the settings. The caller scrolls it. `room` is how wide a table on it can be, in design units: a wider one scrolls sideways, as on a note.
- `fn line(spans: &[Span], path: &str, page: &Page, cx: &App) -> AnyElement` — A line of spans as one run of text that wraps, with its links live.
- `pub fn stat_tile(stat: &Stat, id: ElementId, cx: &App) -> Div` — A metric tile: a label, a large figure that counts up when the tile appears, and a note under it. `id` names the tile.

And 22 more items.

Submodules: [[Controls Module]], [[Table Module]].

## Depends on

- [[Table Module]] — uses `draw_row`, `draw_table`, `measured_floors`, `row_keys`
- [[Doc Module]] — uses `Choice`, `Stat`, `disabled`, `on`
- [[Controls Module]] — uses `row`, `secret_control`, `select_control`, `setting_row`
- [[Reading Module]] — uses `WIDE_MEASURE`, `gutter`, `link_hover`
- [[Icons Module]] — uses `LOGO`, `color`
- [[Entrances Module]] — uses `STAGGER_CAP`
- [[Action]] — uses `Action`
- [[Block]] — uses `Block`

## Used by

- [[codelore-app]] — from `AppView`, `assemble`, `body`, `diagram_stage`
- [[Table Module]] — from `column_needs`, `draw_cell`, `draw_row`, `draw_table`
- [[Backdrop Module]] — from `Shell`, `new`, `render`, `set`
- [[Controls Module]] — from `row`, `secret_control`, `select_control`
- [[Init Module]] — from `Parts`

## Tested by

13 tests in `crates/codelore-app/src/doc_view/tests.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app doc_view::tests::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests are unit tests in `crates/codelore-app/src/doc_view/tests.rs`. They need no window: they test pure helpers.

They hold these promises:

- A page is cut into strips in a fixed order: the title, one strip per block, and for a table longer than `SPLIT_ROWS` a head strip plus one strip per row. A table at the limit stays one strip, an empty page is only its title, and a table inside a card is never split.
- When a page is updated live, `kept_top` keeps the reader's place if it still exists, moves it to the last strip if the page got shorter, and never goes below the first strip.
- The column floors of a table (`column_floors`): a column keeps room for the longest word of its head, a path breaks only after a slash, a command in a code span keeps its text up to a cap, a chip is never squeezed, a share cell keeps its bar and label, and a long text asks only a soft floor. When even the floors that never break are wider than the room, they are kept and `scrolls_sideways` says the table scrolls. Several cases name a real page that once broke.
- Rows are keyed by what they do, not by their place, so removing one does not hand its state to the next.

The file `crates/codelore-app/src/app/tests.rs` is listed as reaching this code, but it asserts nothing about drawing a page.

Unprotected: all drawing. No test draws a block, a link, a select, a secret, the search field or a stat tile, and none checks that an action reaches `on_action`. The cached page, `notify_after_draw`, the `PageSlot` and the remeasure after a zoom change are verified only by running the app.

## Gotchas

- `notify_after_draw` defers the notify. A notify made during a frame marks the view but asks for no frame, so with reduced motion a new page stayed blank until the pointer moved. `PageSlot::set`, `DocPage::show` and `set_search` use it, and act only when something changed.
- A stat tile has no shadow on purpose. Give it one and it paints over the tile before it.
- The page ids include a serial, so state kept for one page does not leak into the next.
- `LinkedLine` is used only when a line has a link. Its highlight index points into the highlight list, so keep link and highlight pushes in step.
- The list keeps measured heights, so `render` calls `remeasure` after a zoom change.
- `DocPage` has no `Controls`. A `Field` draws nothing there, a `Secret` has no input, and a `Select` shows only its chosen label. Pages with those controls must go through `column`.
- `SelectFocusScope` must sit directly around the select: GPUI keys the focus handle by the whole path of element ids, so an element with an id between them hides it.
- Typeahead runs the action of every choice it finds, one per key. Keep the block's `typeahead` flag off for a setting sent to the backend.
- `Block::Search` draws nothing without a `SearchSlot`. `column` never has one.
- Escape on an empty search field passes on, since the app returns true only when it did something.
- A code block's id is a hash of its text, so two blocks with the same text on one page share their scroll position.
- Keep the lines of a code block restricted to sideways scroll, or the wheel's up and down slides the block sideways. A diff also turns ligatures off, so a removed line that starts with `>` keeps its minus.

## See also

- [[_index]]
- [[codelore-app]]
