//! `Tabs` and `Tab`.
//!
//! Sizes are TradingAgent's (`components.ts`, `MuiTab`): 44 px high, 8 px of
//! padding each side, 4 px between tabs, and under the selected tab a bar
//! three pixels thick and 60% of the tab wide. TradingAgent scales that bar
//! in from its middle. GPUI cannot scale an element, so the bar slides from
//! the old tab to the new one on a spring instead, as the indicator of MUI
//! itself slides (`Tabs/Tabs.js`). The selected tab is also tinted and
//! semibold, and a tab under the pointer is tinted and its label brightens,
//! at the strengths in `interaction`.
//!
//! The row is one tab stop and the arrow keys move the focus along it, as in
//! Material UI 9.6.0 (`Tabs/Tabs.js`, and
//! `useRovingTabIndex/useRovingTabIndex.js` in `@mui/utils`): Left and
//! Right, Home and End, wrapping at the ends. Tab stops at the selected tab,
//! or at the one the keys have moved to while the focus is in the row.
//! Moving the focus does not select; Enter or Space does, as
//! `selectionFollowsFocus` is off by default. Something pressable inside a
//! tab, such as a close button, must stay out of the tab order
//! ([`IconButton::tab_stop`](crate::button::IconButton::tab_stop)), or Tab
//! would stop at it too.
//!
//! A tab's state, its focus among it, is kept under its [`Tab::key`], so the
//! focus stays on the same tab while others close or move. When the tab
//! that has the focus goes, the focus moves to the selected tab rather than
//! being lost with it; MUI leaves it to the browser, which drops it on the
//! page.

use std::rc::Rc;

use gpui_kit::base::motion as kit;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, ParentElement as _, Pixels, Point, RenderOnce,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};

use super::base::{Base, Ink, OnClick, OnSecondary, focus_ring, secondary};
use super::interaction::{self, pressed};
use super::menu::{self, Key};
use super::motion::{SNAPPY, scaled};
use super::tokens::{curve, duration, easing};
use crate::scale::px;

/// `MuiTab`: `minHeight: 44`.
pub const HEIGHT: f32 = 44.0;
/// `MuiTab`: `paddingLeft: 8`, `paddingRight: 8`.
const PADDING: f32 = 8.0;
/// `MuiTabs`, `flexContainer`: `gap: 4`.
const GAP: f32 = 4.0;
/// `Tab/Tab.js`: the button text size at a line height of 1.25.
const FONT: f32 = 14.0;
const LINE: f32 = FONT * 1.25;
/// `MuiTab`, `::after`: `height: 3`, `width: 60%`, `maxWidth: 88`.
const BAR: f32 = 3.0;
const BAR_SHARE: f32 = 0.6;
const BAR_MAX: f32 = 88.0;
/// The widest a label gets before it is cut short.
const LABEL_MAX: f32 = 180.0;

/// Where the bar sits under a tab that starts at `left` and is `width` wide:
/// its own left edge and width.
pub fn bar(left: f32, width: f32) -> (f32, f32) {
    let bar = (width * BAR_SHARE).min(BAR_MAX);
    (left + (width - bar) / 2.0, bar)
}

/// The key that moves the focus along a row of tabs, from the name GPUI
/// gives it. `Tabs.js`, horizontal: `ArrowLeft` and `ArrowRight`, `Home` and
/// `End`.
pub fn focus_key(name: &str) -> Option<Key> {
    match name {
        "left" => Some(Key::Up),
        "right" => Some(Key::Down),
        "home" => Some(Key::Home),
        "end" => Some(Key::End),
        _ => None,
    }
}

/// The tab the focus moves to from `current` in a row of `count`.
/// `useRovingTabIndex.js`: `wrap = true`, so it wraps at both ends.
pub fn focus_target(current: usize, count: usize, key: Key) -> usize {
    menu::step(current, count, key)
}

/// The tab Tab stops at: the one holding the focus, while the focus is in
/// the row, and otherwise the selected one. `Tabs.js`: `activeItemId` is
/// `undefined` while the focus is within the list, and the selected value
/// when it is outside.
pub fn tab_stop(selected: usize, focused: Option<usize>, count: usize) -> usize {
    focused.unwrap_or(selected).min(count.saturating_sub(1))
}

/// Where the focus goes when the tab with the key `held` had it in the last
/// frame and the row's tabs now have `keys`: nowhere while that tab is still
/// in the row, wherever it has moved, for its focus is kept under its key;
/// to the selected tab once it is gone. `None` too when no tab is left.
pub fn refocus(held: u64, keys: &[u64], selected: usize) -> Option<usize> {
    if keys.is_empty() || keys.contains(&held) {
        return None;
    }
    Some(selected.min(keys.len() - 1))
}

/// What choosing the tab at an index does.
type OnSelect = Rc<dyn Fn(usize, &mut Window, &mut App)>;
/// What a press of the right or the middle button on the tab at an index
/// does, and where in the window it was.
type OnTabSecondary = Rc<dyn Fn(usize, MouseButton, Point<Pixels>, &mut Window, &mut App)>;

/// One tab: its label and, optionally, something after it, such as a close
/// button.
pub struct Tab {
    label: SharedString,
    suffix: Option<AnyElement>,
    key: Option<u64>,
}

impl Tab {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            suffix: None,
            key: None,
        }
    }

    /// What the tab is known by from frame to frame, so that its state, the
    /// focus among it, stays with it while tabs before it close or the row
    /// is reordered: a number no other tab of the row has. Without one a
    /// tab is known by its place. Give every tab of a row a key, or none.
    pub fn key(mut self, key: u64) -> Self {
        self.key = Some(key);
        self
    }

    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }
}

impl gpui_kit::prelude::FluentBuilder for Tab {}

/// A row of tabs with a bar under the selected one. Tabs that do not fit
/// scroll sideways, with the wheel too, and a newly selected tab scrolls
/// into view.
#[derive(IntoElement)]
pub struct Tabs {
    id: SharedString,
    tabs: Vec<Tab>,
    selected: usize,
    on_select: Option<OnSelect>,
    on_secondary: Option<OnTabSecondary>,
}

impl Tabs {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected: 0,
            on_select: None,
            on_secondary: None,
        }
    }

    /// What a press of the right or the middle button on a tab does.
    pub fn on_secondary(
        mut self,
        on_secondary: impl Fn(usize, MouseButton, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_secondary = Some(Rc::new(on_secondary));
        self
    }

    pub fn tabs(mut self, tabs: impl IntoIterator<Item = Tab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    pub fn on_select(mut self, on_select: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(on_select));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = interaction::current(cx);
        let theme = cx.theme();
        let (primary, muted, foreground, radius) = (
            theme.primary,
            theme.muted_foreground,
            theme.foreground,
            theme.radius / px(1.),
        );
        let row_id = ElementId::Name(self.id.clone());
        // Where each tab was drawn last frame, from the left of the row.
        let places = window.use_keyed_state(row_id.clone(), cx, |_, _| Vec::<(f32, f32)>::new());
        let place = places.read(cx).get(self.selected).copied();
        let count = self.tabs.len();
        // The row scrolls; a tab that has just been selected is brought into
        // view, once, so that the wheel can still move it out again.
        let scroll = window.use_keyed_state(
            ElementId::NamedChild(row_id.clone().into(), "scroll".into()),
            cx,
            |_, _| (ScrollHandle::new(), usize::MAX),
        );
        let (handle, shown) = scroll.read(cx).clone();
        if shown != self.selected {
            handle.scroll_to_item(self.selected);
            let selected = self.selected;
            scroll.update(cx, |(_, shown), _| *shown = selected);
        }

        // Each tab's state is kept under its key, its place when it has none.
        let keys: Vec<u64> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| tab.key.unwrap_or(index as u64))
            .collect();
        let tab_id = |key: u64| ElementId::NamedInteger(self.id.clone(), key);
        // Tab stops at one tab: the one the keys are on, else the selected.
        let bases: Vec<Base> = keys
            .iter()
            .map(|key| Base::new(&tab_id(*key), false, window, cx))
            .collect();
        let handles: Vec<FocusHandle> = bases.iter().map(|base| base.handle(cx)).collect();
        let focused = handles.iter().position(|handle| handle.is_focused(window));
        // The tab that had the focus in the last frame, with its handle: once
        // the tab is gone, nothing else holds the handle the window's focus is
        // still on.
        let held = window.use_keyed_state(
            ElementId::NamedChild(row_id.clone().into(), "held".into()),
            cx,
            |_, _| None::<(u64, FocusHandle)>,
        );
        let lost = match focused {
            Some(place) => {
                let now = (keys[place], handles[place].clone());
                held.update(cx, |held, _| *held = Some(now));
                None
            }
            None => held
                .update(cx, |held, _| held.take())
                .filter(|(_, gone)| gone.is_focused(window))
                .and_then(|(key, gone)| Some((refocus(key, &keys, self.selected)?, gone))),
        };
        if let Some((target, gone)) = &lost {
            // Not while the frame is drawn: once it is, and only if nothing
            // else has taken the focus meanwhile.
            let (gone, to) = (gone.clone(), handles[*target].clone());
            window.defer(cx, move |window, cx| {
                if gone.is_focused(window) {
                    to.focus(window, cx);
                }
            });
        }
        let stop = tab_stop(
            self.selected,
            focused.or(lost.map(|(target, _)| target)),
            count,
        );
        for (index, base) in bases.iter().enumerate() {
            base.set_tab_stop(index == stop, cx);
        }
        let on_key = {
            let handles = handles.clone();
            let handle = handle.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(key) = focus_key(event.keystroke.key.as_str()) else {
                    return;
                };
                // Only while the focus is on a tab, not on a button in one.
                let Some(current) = handles.iter().position(|handle| handle.is_focused(window))
                else {
                    return;
                };
                let target = focus_target(current, handles.len(), key);
                cx.stop_propagation();
                handles[target].focus(window, cx);
                // The tab the keys moved to comes into view.
                handle.scroll_to_item(target);
            }
        };

        let mut row = h_flex()
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .gap(px(GAP))
            .on_children_prepainted({
                let places = places.clone();
                move |bounds, _, cx| {
                    let Some(origin) = bounds.first().map(|first| first.origin.x) else {
                        return;
                    };
                    // The bar, when it is drawn, is the last child.
                    let measured: Vec<(f32, f32)> = bounds
                        .iter()
                        .take(count)
                        .map(|tab| ((tab.origin.x - origin) / px(1.), tab.size.width / px(1.)))
                        .collect();
                    places.update(cx, |places, cx| {
                        if *places != measured {
                            *places = measured;
                            cx.notify();
                        }
                    });
                }
            })
            .id(row_id.clone())
            .on_key_down(on_key)
            .overflow_x_scroll()
            .track_scroll(&handle);

        for (((index, tab), base), key) in self.tabs.into_iter().enumerate().zip(bases).zip(keys) {
            let id = tab_id(key);
            let selected = index == self.selected;
            let policy =
                kit::Transition::new(scaled(duration::SHORTEST)).ease(easing(curve::EASE_IN_OUT));
            let hover = kit::transition(
                (id.clone(), "hover"),
                if base.hovered { 1.0 } else { 0.0 },
                policy.clone(),
                window,
                cx,
            );
            // The selected tab is tinted, and any tab more under the pointer.
            let fill_to = primary.opacity(
                if selected { look.tab_selected } else { 0.0 }
                    + if base.hovered { look.tab_hover } else { 0.0 },
            );
            let fill = kit::transition((id.clone(), "fill"), fill_to, policy, window, cx);
            let fill = pressed(fill, look.pressed, base.press);
            let color = if selected {
                primary
            } else {
                // A muted label moves toward the text color under the pointer.
                muted.blend(foreground.opacity(look.tab_hover_text * hover))
            };
            let weight = if selected {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            };
            let on_click = self.on_select.clone().map(|on_select| {
                Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    on_select(index, window, cx)
                }) as OnClick
            });
            let element = h_flex()
                .id(id)
                .relative()
                .flex_shrink_0()
                .h_full()
                .px(px(PADDING))
                .gap(px(GAP))
                .items_center()
                .rounded_t(px(radius))
                .bg(fill)
                .text_color(color)
                .text_size(px(FONT))
                .line_height(px(LINE))
                .font_weight(weight)
                .when(base.focused, |tab| tab.shadow(vec![focus_ring(primary)]))
                .child(div().max_w(px(LABEL_MAX)).truncate().child(tab.label))
                .children(tab.suffix);
            let ink = Ink {
                radius: 0.0,
                centered: false,
                color,
            };
            let on_secondary = self.on_secondary.clone().map(|on_secondary| {
                Rc::new(
                    move |button: MouseButton,
                          at: Point<Pixels>,
                          window: &mut Window,
                          cx: &mut App| {
                        on_secondary(index, button, at, window, cx)
                    },
                ) as OnSecondary
            });
            row = row.child(secondary(
                base.attach(element, ink, false, on_click, cx),
                on_secondary,
            ));
        }

        // The bar appears once the selected tab has been measured, and from
        // then on follows the selection on a spring.
        if let Some((left, width)) = place {
            let (left, width) = bar(left, width);
            let policy = SNAPPY.policy(0.1);
            let left = kit::spring((row_id.clone(), "bar-left"), left, policy, window, cx);
            let width = kit::spring((row_id, "bar-width"), width, policy, window, cx);
            row = row.child(
                div()
                    .absolute()
                    .bottom_0()
                    .left(px(left))
                    .w(px(width.max(0.0)))
                    .h(px(BAR))
                    .rounded_t(px(BAR))
                    .bg(primary),
            );
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses the keys `names` in a row of `count` tabs with the focus on
    /// `from`, and gives where the focus is after each.
    fn rove(from: usize, count: usize, names: &[&str]) -> Vec<usize> {
        names
            .iter()
            .scan(from, |at, name| {
                *at = focus_target(*at, count, focus_key(name).unwrap());
                Some(*at)
            })
            .collect()
    }

    #[test]
    fn the_arrow_keys_wrap_at_both_ends() {
        // Right from the last tab comes round to the first, Left from the
        // first to the last.
        assert_eq!(rove(2, 4, &["right", "right", "right"]), [3, 0, 1]);
        assert_eq!(rove(1, 4, &["left", "left", "left"]), [0, 3, 2]);
        // Home and End go to the ends from anywhere, and stay there.
        assert_eq!(rove(2, 4, &["home", "home", "end", "end"]), [0, 0, 3, 3]);
        // A row of one has nowhere to go.
        assert_eq!(rove(0, 1, &["left", "right", "home", "end"]), [0, 0, 0, 0]);
    }

    #[test]
    fn only_the_arrows_home_and_end_move_the_focus() {
        // Up and Down are a vertical row's; Enter and Space select.
        for name in ["up", "down", "enter", "space", "a", "tab", "delete"] {
            assert_eq!(focus_key(name), None, "{name}");
        }
    }

    #[test]
    fn tab_stops_at_the_focused_tab_while_the_focus_is_in_the_row() {
        // (selected, focused, count, the tab stop)
        for (selected, focused, count, stop) in [
            // The focus is outside: Tab comes into the row at the selection.
            (2, None, 4, 2),
            // The keys moved the focus to the first tab: Shift+Tab out and
            // Tab back comes to it, not to the selection.
            (2, Some(0), 4, 0),
            (2, Some(2), 4, 2),
            // The selection is past the end, as for a frame after the last
            // tab closes.
            (9, None, 4, 3),
            (0, None, 1, 0),
            (0, None, 0, 0),
        ] {
            assert_eq!(
                tab_stop(selected, focused, count),
                stop,
                "selected {selected}, focused {focused:?}, {count} tabs"
            );
        }
    }

    #[test]
    fn the_keys_then_tab_out_and_back_return_to_where_they_left_the_focus() {
        // Tab 1 of 4 selected; Right three times wraps round to the first.
        let at = *rove(1, 4, &["right", "right", "right"]).last().unwrap();
        assert_eq!(at, 0);
        assert_eq!(tab_stop(1, Some(at), 4), 0);
    }

    #[test]
    fn closing_another_tab_leaves_the_focus_on_its_tab() {
        // The keys are on the last tab (key 13) and Ctrl+W closes the
        // selected one (key 11): the focused tab is still there, one place
        // to the left, and keeps the focus and the tab stop.
        let keys = [10, 12, 13];
        assert_eq!(refocus(13, &keys, 1), None);
        let place = keys.iter().position(|key| *key == 13);
        assert_eq!(tab_stop(1, place, keys.len()), 2);
    }

    #[test]
    fn the_focus_follows_its_tab_when_the_row_is_reordered() {
        let keys = [13, 10, 11, 12];
        assert_eq!(refocus(13, &keys, 2), None);
        let place = keys.iter().position(|key| *key == 13);
        assert_eq!(tab_stop(2, place, keys.len()), 0);
    }

    #[test]
    fn the_focus_goes_to_the_selected_tab_when_its_own_tab_closes() {
        // The focused tab (key 13) has closed; tab 1 is selected.
        assert_eq!(refocus(13, &[10, 11, 12], 1), Some(1));
        // The selection can be past the end for a frame: the last tab.
        assert_eq!(refocus(13, &[10], 3), Some(0));
        // With no tab left there is nowhere to go.
        assert_eq!(refocus(13, &[], 0), None);
    }

    #[test]
    fn the_bar_is_centred_under_its_tab() {
        // 60% of a 100 px tab, centred.
        for (start, expected) in [(0.0, 20.0), (50.0, 70.0)] {
            let (left, width) = bar(start, 100.0);
            assert!((left - expected).abs() < 1e-3, "{left}");
            assert!((width - 60.0).abs() < 1e-3, "{width}");
        }
    }

    #[test]
    fn the_bar_stops_growing_under_a_wide_tab() {
        let (left, width) = bar(10.0, 300.0);
        assert_eq!(width, 88.0);
        assert_eq!(left, 10.0 + (300.0 - 88.0) / 2.0);
    }

    #[test]
    fn the_bar_never_leaves_its_tab() {
        for width in [0.0, 12.0, 90.0, 146.0, 360.0] {
            let (left, bar_width) = bar(7.0, width);
            assert!(left >= 7.0 && left + bar_width <= 7.0 + width + 1e-3);
        }
    }
}
