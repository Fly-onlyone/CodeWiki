---
tags: [core, gpui-mui, module]
---

# Tabs Module

> `Tabs` and `Tab`.

## What it does

A row of tabs for the app's tab bar. Each `Tab` has a label, an optional suffix such as a close button, and an optional key. `Tabs` draws them with a bar under the selected one and calls back with the index when one is chosen. It can also call back with the index, the mouse button and the position when the right or the middle button is pressed on a tab, so the app can open a tab menu or close a tab.

Tabs that do not fit scroll sideways, with the wheel too, and a newly selected tab scrolls into view.

The row is one tab stop, as in Material UI 9.6.0. Left, Right, Home and End move the focus along it and wrap at the ends. They do not select; Enter or Space does.

Sizes follow TradingAgent: 44 px high, 8 px padding, 4 px gap. The selected tab is tinted and semibold. A tab under the pointer is tinted too, and its muted label brightens toward the text color. The strengths come from [[Interaction Module]]. The bar slides from the old tab to the new one on a spring, because GPUI cannot scale an element in from its middle. The code is in the `gpui-mui` crate.

## Source

- `crates/gpui-mui/src/tabs.rs` — module `gpui_mui::tabs`

## How it works

The row cannot know where its tabs are before they are laid out. `Tabs::render` keeps a keyed state of each tab's left edge and width. `on_children_prepainted` measures the tabs after each paint and stores the result, and notifies only when it changed.

On the next frame, the selected tab's measure goes through `bar`, which makes a bar 60% of the tab wide, at most 88 px, centred. Two springs (`bar-left`, `bar-width`) move the bar there. Until the first measure exists, no bar is drawn. The bar is a child of the scrolling row, so it scrolls with the tabs.

A keyed state remembers which index was last brought into view. When the selected index differs, `scroll_to_item` runs once, so the wheel can still move the tab out of view again.

Each tab gets its own `Base` (see [[Base Module]]), keyed by `Tab::key`, or by its place when it has none. Its fill is primary at the selected strength plus the hover strength, eased by a transition, then raised by `pressed` while pressed. Its label is primary when selected, else muted and blended toward the foreground by hover. Each tab is wrapped with `secondary`, which adds the right and middle button handlers.

Focus: `tab_stop` picks the one tab Tab stops at, the focused tab while focus is in the row, else the selected one, and `set_tab_stop` applies it. `focus_key` and `focus_target` (which reuses `menu::step`) turn Left, Right, Home and End into a new focused tab, scrolled into view. A keyed state remembers which tab held the focus last frame. If its key is gone, `refocus` returns the selected tab, and a deferred call moves the focus there, but only if nothing else took it meanwhile.

## Items

- `pub const HEIGHT: f32` — `MuiTab`: `minHeight: 44`.
- `const PADDING: f32` — `MuiTab`: `paddingLeft: 8`, `paddingRight: 8`.
- `const GAP: f32` — `MuiTabs`, `flexContainer`: `gap: 4`.
- `const FONT: f32` — `Tab/Tab.js`: the button text size at a line height of 1.25.
- `const BAR: f32` — `MuiTab`, `::after`: `height: 3`, `width: 60%`, `maxWidth: 88`.
- `const LABEL_MAX: f32` — the widest a label gets before it is cut short.
- `pub fn bar(left: f32, width: f32) -> (f32, f32)` — where the bar sits under a tab that starts at `left` and is `width` wide: its own left edge and width.
- `pub fn focus_key(name: &str) -> Option<Key>` — the key that moves the focus along a row of tabs, from the name GPUI gives it. `Tabs.js`, horizontal: `ArrowLeft` and `ArrowRight`, `Home` and `End`.
- `pub fn focus_target(current: usize, count: usize, key: Key) -> usize` — the tab the focus moves to from `current` in a row of `count`. `useRovingTabIndex.js`: `wrap = true`, so it wraps at both ends.
- `pub fn tab_stop(selected: usize, focused: Option<usize>, count: usize) -> usize` — the tab Tab stops at: the one holding the focus, while the focus is in the row, and otherwise the selected one. `Tabs.js`: `activeItemId` is `undefined` while the focus is within the list, and the selected value when it is outside.
- `pub fn refocus(held: u64, keys: &[u64], selected: usize) -> Option<usize>` — where the focus goes when the tab with the key `held` had it in the last frame and the row's tabs now have `keys`: nowhere while that tab is still in the row, wherever it has moved, for its focus is kept under its key; to the selected tab once it is gone. `None` too when no tab is left.
- `type OnSelect = Rc<dyn Fn(usize, &mut Window, &mut App)>` — what choosing the tab at an index does.
- `type OnTabSecondary = Rc<dyn Fn(usize, MouseButton, Point<Pixels>, &mut Window, &mut App)>` — what a press of the right or the middle button on the tab at an index does, and where in the window it was.
- `pub struct Tab` — one tab: its label and, optionally, something after it, such as a close button.
- `pub struct Tabs` — A row of tabs with a bar under the selected one. Tabs that do not fit scroll sideways, with the wheel too, and a newly selected tab scrolls into view.

And 3 more private items with no comment.

## Depends on

- [[Base Module]] — uses `Base`, `Ink`, `OnClick`, `OnSecondary`
- [[Interaction Module]] — uses `current`, `pressed`
- [[Menu Module]] — uses `Key`, `step`
- [[Motion Module (mui)]] — uses `SNAPPY`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`
- [[Tokens Module]] — uses `easing`
- [[Curve Module]] — uses `EASE_IN_OUT`

## Used by

- [[codewiki-app]] — from `tab_bar`

## Gotchas

- The bar appears one frame late, after the first measure. A selected index with no measured tab draws no bar.
- The bar is the last child of the row. The measuring code takes only the first `count` children so the bar is not counted as a tab.
- Labels are cut at 180 px.
- A tab does not size itself to the bar: a very narrow tab still gets a bar inside its own bounds, never outside.
- A tab's own suffix, such as a close button, takes its press alone, since a control stops propagation of its mouse down.
- The selected tab scrolls into view only when the selection changes, not on every frame.
- Give every tab a key, or none. Without keys a tab is known by its place, so its focus does not stay with it when tabs before it close.
- Something pressable inside a tab must call `IconButton::tab_stop(false)`, or Tab would stop at it too.
- Arrow keys act only while a tab itself has the focus, not a button inside one, and a key with a modifier is ignored.
- Moving the focus does not select. MUI's `selectionFollowsFocus` is off by default, and so it is here.
- When the focused tab closes, the focus goes to the selected tab. MUI leaves it to the browser, which drops it.

## See also

- [[_index]]
- [[gpui-mui]]
