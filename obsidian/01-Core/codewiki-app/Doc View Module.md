---
tags: [core, codewiki-app, module]
---

# Doc View Module

> Draws a `Doc` with the `mui` components.

## What it does

Draws a generated page (a `Doc`: title, lead and blocks such as text, tables, cards, stats, settings rows and buttons) with the `mui` components. `mui` is the app's name for the published `gpui-mui` crate, which `crates/codewiki-app/src/mui.rs` re-exports. The module does not decide what a link, row or button does. Each one reports an `Action` to the caller.

The page is its own view, `DocPage`, drawn cached, so a ripple or hover in the window's chrome does not rebuild a long table on every frame (that once cost 40% of a processor core). GPUI reuses a cached view only while no cached view around it is redrawn. The app is itself cached inside the backdrop's shell, so the shell draws the page beside the app, and the app tells it where through a `PageSlot`.

## Source

- `crates/codewiki-app/src/doc_view.rs` — module `codewiki_app::doc_view`

## How it works

`strips` cuts a page into strips: the title, one strip for each block, and for a table of more than 12 rows (`SPLIT_ROWS`) a head strip plus one strip for each row. `DocPage` hands them to a GPUI `list`, which builds only the strips on screen plus 400 px beyond (`OVERDRAW`). The whole page rises into place with `Enter::page()`. `draw_strip` adds the side gutter and spacing. The first strips (fewer than `STAGGER_CAP`, from [[Entrances Module]]) arrive one after another with `Enter::card(index)`; table rows use the quicker `Enter::row`.

`draw` turns one block into elements. Controls report through `on_action`. `draw_row` draws a [[Row]] as a list item button: its `selected` and `highlighted` marks become the button's own states. `show` swaps the page: a new page starts at the top, the same page with new content keeps its scroll place (`kept_top` clamps it). A zoom change re-measures the list.

`column` draws a short page whole with live controls, such as a settings category. Only it has `Controls` for text inputs and selects. Settings blocks share one row layout: name and help on the left, control on the right, and under it the lock reason or the last change's news.

`select_control` draws the closed control of a select. A click asks the owner to open the list. With `typeahead` set, typing finds a choice and runs its action through `on_action`.

`line` turns spans into one wrapping run of text. A line with links becomes a `LinkedLine`, which keeps the index of the hovered link.

`Search` draws Home's search field from a `SearchSlot`, which `DocPage::set_search` takes from the app. The app owns the input and draws the page again as the text changes, so the list shows only the matches. The field sends Escape, Up and Down to the app through `on_key`.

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
- `column` — A short page drawn whole, with live controls: a category of the settings. The caller scrolls it.
- `fn line(spans: &[Span], path: &str, page: &Page, cx: &App) -> AnyElement` — A line of spans as one run of text that wraps, with its links live.
- `pub fn stat_tile(stat: &Stat, id: ElementId, cx: &App) -> Div` — A metric tile: a label, a large figure that counts up when the tile appears, and a note under it. `id` names the tile.

And 22 more items.

Submodules: [[Controls Module]], [[Table Module]].

## Depends on

- [[Doc Module]] — uses `Choice`, `Stat`, `Table`, `disabled`
- [[Table Module]] — uses `PATH_PART_CAP`, `column_floors`, `draw_row`, `draw_table`
- [[Controls Module]] — uses `row`, `secret_control`, `select_control`, `setting_row`
- [[Reading Module]] — uses `WIDE_MEASURE`, `gutter`, `link_hover`
- [[Doc]] — uses `Doc`, `heading`, `new`
- [[Icons Module]] — uses `LOGO`, `color`
- [[Row]] — uses `new`, `selected`
- [[Connection Module]] — uses `reset`

## Used by

- [[codewiki-app]] — from `AppView`, `assemble`, `body`, `diagram_stage`
- [[Table Module]] — from `column_floors`, `draw_cell`, `draw_row`, `draw_table`
- [[Backdrop Module]] — from `Shell`, `new`, `render`, `set`
- [[Controls Module]] — from `row`, `secret_control`, `select_control`
- [[Init Module]] — from `Parts`

## Tested by

9 tests inline in `crates/codewiki-app/src/doc_view.rs`.

```sh
cargo test -p codewiki-app doc_view::tests::
```

## What the tests protect

The tests are unit tests inside `crates/codewiki-app/src/doc_view.rs`. They need no window: they test only the two pure helpers `strips` and `kept_top`.

They hold these promises:

- A page is cut into strips in a fixed order: the title, one strip per block, and for a table longer than `SPLIT_ROWS` a head strip plus one strip per row. A table at the limit stays one strip. An empty page is only its title.
- A table inside a card is never split, however long.
- When a page is updated live, `kept_top` keeps the reader's place if it still exists, moves it to the last strip if the page got shorter, and never goes below the first strip.

What they leave unprotected: all of the drawing. No test draws a block, a link, a select, a secret, the search field or a stat tile, and none checks that an action reaches `on_action`. The cached page, the deferred notify (`notify_after_draw`), the `PageSlot` and the remeasure after a zoom change are verified only by running the app. A change to how a block looks or behaves passes every test here.

## Gotchas

- `notify_after_draw` defers the notify. A notify made during a frame marks the view but asks for no frame, so with reduced motion a new page stayed blank until the pointer moved. `PageSlot::set`, `DocPage::show` and `DocPage::set_search` use it, and so does the app when it changes a note view's top room for the find card (`space_for_find`) or when the find results change.
- `PageSlot::set` is cheap each frame. It tells the reader only when the place changed. `DocPage::show` and `set_search` are cheap each frame too.
- The page ids include a serial, so state kept for one page does not leak into the next.
- `LinkedLine` is used only when a line has a link. Its highlight index points into the highlight list, so keep link and highlight pushes in step.
- The list keeps measured heights. A strip off screen is not re-measured on a zoom change unless `remeasure` is called, which `render` does.
- `DocPage` has no `Controls`. A `Field` input draws nothing there, a `Secret` has no input to type in, and a `Select` shows only its chosen label, with no list to open. Pages with those controls must go through `column`.
- Typeahead runs the action of every choice it finds, one per key. The block's `typeahead` flag must stay off for a setting sent to the backend.
- `Block::Search` draws nothing without a `SearchSlot`. `column` never has one.
- A key the app used does not reach the input. Home's search keys return true only when they did something, so Escape on an empty field passes on as usual.
- A table inside a card is never split into row strips, however long it is.

## See also

- [[_index]]
- [[codewiki-app]]
