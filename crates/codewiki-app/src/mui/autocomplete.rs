//! `Autocomplete`'s list: the choices that hang under a text field while it
//! is typed in.
//!
//! Anatomy is MUI's (`Autocomplete/Autocomplete.js`): a `Paper` as wide as
//! the field hangs under it and holds a listbox at most 40% of the window
//! high, with 8 pixels above and below its rows. Choices are grouped under a
//! `ListSubheader` each. When nothing matches, a quiet line says so, padded
//! 14 by 16 pixels.
//!
//! The field keeps the focus and its keys: the owner keeps which row is
//! highlighted, moves it with the arrow keys and chooses it on Enter. A press
//! on the list does not take the focus from the field (a row's press never
//! moves the focus, and the paper takes the rest); MUI's listbox keeps a
//! press from taking the focus the same way. A click on a row chooses it. A
//! press anywhere else does move the focus, and the owner closes the list
//! when the field loses it. Nothing covers the window, as a menu's scrim
//! does: the field under the pointer must still take presses.
//!
//! Two things MUI does are left out. Its rows are 48 pixels high on touch
//! screens; here they are always the dense list's. And its group headings
//! stick to the top while their group scrolls; GPUI has no sticky position.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Anchor, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, RenderOnce, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, anchored, deferred, div, point,
};

use super::list::{self, ListItemButton};
use super::motion::{Enter, EnterExt as _};
use super::surfaces;
use crate::contrast::{self, Rgb};
use crate::icons::Glyph;
use crate::zoom::px;

/// The list is raised as the app's menus are (`Popover.js`: elevation 8).
/// `Autocomplete.js` gives its `Paper` no elevation of its own, so `Paper.js`
/// defaults to 1, and at 1 the list did not stand out from a page of rows
/// like its own: on Home the projects showed cut off right under the
/// suggestions and the two read as one doubled list.
const ELEVATION: usize = 8;

/// `styles/getOverlayAlpha.js`: how much white `Paper.js` lays over a raised
/// surface in a dark theme, `4.5 * ln(elevation + 1) + 2` percent. A shadow
/// hardly shows on a dark page, so there the lighter surface is what lifts
/// the list off it: 12% at elevation 8.
fn overlay_alpha(elevation: usize) -> f32 {
    if elevation == 0 {
        return 0.0;
    }
    ((4.5 * (elevation as f32 + 1.0).ln() + 2.0) / 100.0).min(1.0)
}

/// How much white the list's surface takes in a dark theme: MUI's share for
/// its elevation, or the most below it that still leaves each of `texts`
/// readable on the surface (`contrast::AA`). The quiet second line of a row
/// is the first to go: at MUI's 12% it fell under AA in Everforest Dark. A
/// text that is not readable on the plain surface either does not hold the
/// list down.
fn lift(surface: Rgb, texts: &[Rgb]) -> f32 {
    const STEP: f32 = 0.005;
    let holds = |share: f32| {
        let lifted = contrast::over(contrast::WHITE, share, surface);
        texts.iter().all(|&text| {
            contrast::ratio(text, surface) < contrast::AA
                || contrast::ratio(text, lifted) >= contrast::AA
        })
    };
    let mut share = overlay_alpha(ELEVATION);
    while share > 0.0 && !holds(share) {
        share = (share - STEP).max(0.0);
    }
    share
}

/// A theme color as the contrast module takes it.
fn rgb(color: Hsla) -> Rgb {
    let color = color.to_rgb();
    [color.r, color.g, color.b]
}
/// `Autocomplete.js`, listbox: `maxHeight: '40vh'`.
const HEIGHT_SHARE: f32 = 0.4;
/// `Autocomplete.js`, listbox: `padding: '8px 0'`.
const LIST_PADDING: f32 = 8.0;
/// `Autocomplete.js`, `noOptions`: `padding: '14px 16px'`.
const EMPTY_PADDING: (f32, f32) = (14.0, 16.0);
/// Between the field and the list. MUI's popper touches the field; the
/// app's menus hang 4 pixels under theirs, and so does this list.
const GAP: f32 = 4.0;
/// `Popover.js`: `marginThreshold = 16`, the least distance to the window's
/// edge, as for the app's menus.
const WINDOW_MARGIN: f32 = 16.0;

/// What a chosen row does: it is given the row's place in the list.
type OnIndex = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// One choice.
pub struct Choice {
    icon: Glyph,
    label: SharedString,
    secondary: Option<SharedString>,
    code: bool,
}

impl Choice {
    pub fn new(icon: Glyph, label: impl Into<SharedString>) -> Self {
        Self {
            icon,
            label: label.into(),
            secondary: None,
            code: false,
        }
    }

    /// A quieter line under the label.
    pub fn secondary(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary = Some(text.into());
        self
    }

    /// Set the label in the code font.
    pub fn code(mut self, code: bool) -> Self {
        self.code = code;
        self
    }
}

/// Choices under one heading.
pub struct Group {
    label: SharedString,
    choices: Vec<Choice>,
}

impl Group {
    pub fn new(label: impl Into<SharedString>, choices: Vec<Choice>) -> Self {
        Self {
            label: label.into(),
            choices,
        }
    }
}

/// The list under a field. Rows are counted across the groups, in order.
#[derive(IntoElement)]
pub struct Listbox {
    id: SharedString,
    anchor: Bounds<Pixels>,
    groups: Vec<Group>,
    highlighted: Option<usize>,
    empty: SharedString,
    on_select: Option<OnIndex>,
}

impl Listbox {
    /// `anchor` is where the field is drawn.
    pub fn new(id: impl Into<SharedString>, anchor: Bounds<Pixels>) -> Self {
        Self {
            id: id.into(),
            anchor,
            groups: Vec::new(),
            highlighted: None,
            empty: "No options".into(),
            on_select: None,
        }
    }

    /// Add a group; a group with no choices is not shown.
    pub fn group(mut self, group: Group) -> Self {
        self.groups.push(group);
        self
    }

    /// The row the keys act on; none while the keys act on the field.
    pub fn highlighted(mut self, highlighted: Option<usize>) -> Self {
        self.highlighted = highlighted;
        self
    }

    /// What the list says when no group has a choice: MUI's `noOptionsText`.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = text.into();
        self
    }

    /// Called with a row's place when it is clicked.
    pub fn on_select(mut self, on_select: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(on_select));
        self
    }
}

/// The scroll position of a list, and the row it last brought into view.
struct Scroll {
    handle: ScrollHandle,
    shown: Option<usize>,
}

impl RenderOnce for Listbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let max_height = window.viewport_size().height * HEIGHT_SHARE;
        let named = |name: &'static str| {
            ElementId::NamedChild(Arc::new(ElementId::Name(self.id.clone())), name.into())
        };

        let mut rows = div().py(px(LIST_PADDING));
        // The place of the highlighted row among the list's children, for
        // the scroll handle, which counts headings too.
        let (mut index, mut child, mut highlighted_child) = (0, 0, None);
        for group in self.groups {
            if group.choices.is_empty() {
                continue;
            }
            rows = rows.child(list::subheader(group.label, cx));
            child += 1;
            for choice in group.choices {
                let highlighted = self.highlighted == Some(index);
                if highlighted {
                    highlighted_child = Some(child);
                }
                let on_select = self.on_select.clone();
                let row = ListItemButton::new(
                    ElementId::NamedInteger(self.id.clone(), index as u64),
                    choice.label,
                )
                .icon(choice.icon)
                .code(choice.code)
                .highlighted(highlighted)
                .when_some(choice.secondary, ListItemButton::secondary)
                .on_click(move |_, window, cx| {
                    if let Some(on_select) = &on_select {
                        on_select(index, window, cx);
                    }
                });
                rows = rows.child(row);
                index += 1;
                child += 1;
            }
        }
        if index == 0 {
            rows = rows.child(
                div()
                    .py(px(EMPTY_PADDING.0 - LIST_PADDING))
                    .px(px(EMPTY_PADDING.1))
                    .text_color(muted)
                    .child(self.empty),
            );
        }

        let scroll_id = named("scroll");
        let scroll = window.use_keyed_state(scroll_id.clone(), cx, |_, _| Scroll {
            handle: ScrollHandle::new(),
            shown: None,
        });
        let handle = scroll.update(cx, |scroll, _| {
            if scroll.shown != highlighted_child {
                scroll.shown = highlighted_child;
                if let Some(child) = highlighted_child {
                    scroll.handle.scroll_to_item(child);
                }
            }
            scroll.handle.clone()
        });

        let surface = {
            let theme = cx.theme();
            if theme.is_dark() {
                let texts = [rgb(theme.popover_foreground), rgb(theme.muted_foreground)];
                let white = Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 1.0,
                    a: lift(rgb(theme.popover), &texts),
                };
                theme.popover.blend(white)
            } else {
                theme.popover
            }
        };
        let paper = surfaces::paper(ELEVATION, cx)
            .bg(surface)
            .w(self.anchor.size.width)
            .overflow_hidden()
            .occlude()
            // A press on the list, rows or not, leaves the focus in the field.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .child(
                rows.id(scroll_id)
                    .max_h(max_height)
                    .overflow_y_scroll()
                    .track_scroll(&handle),
            )
            .enter(named("in"), Enter::MENU);

        deferred(
            anchored()
                .attach(self.anchor, Anchor::BottomLeft)
                .anchor(Anchor::TopLeft)
                .offset(point(px(0.), px(GAP)))
                .snap_to_window_with_margin(px(WINDOW_MARGIN))
                .child(paper),
        )
        .with_priority(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_raised_surface_gets_muis_overlay() {
        assert_eq!(overlay_alpha(0), 0.0);
        // `getOverlayAlpha.js`: 5% at elevation 1, 12% at 8, 16% at 24.
        assert!((overlay_alpha(1) - 0.051).abs() < 0.001);
        assert!((overlay_alpha(8) - 0.119).abs() < 0.001);
        assert!((overlay_alpha(24) - 0.165).abs() < 0.001);
        assert!(overlay_alpha(ELEVATION) > overlay_alpha(1));
    }

    /// The lighter surface must not cost the list its text: a row's label
    /// and the quieter line under it, in every bundled dark theme.
    #[test]
    fn the_lifted_list_keeps_every_bundled_dark_theme_readable() {
        use crate::contrast::{AA, WHITE};
        let mut themes = 0;
        let mut least = 1.0_f32;
        for content in crate::bundled_themes::BUNDLED {
            let set: serde_json::Value = serde_json::from_str(content).unwrap();
            for theme in set["themes"].as_array().unwrap() {
                if theme["mode"] != "dark" {
                    continue;
                }
                let color = |key: &str| {
                    theme["colors"][key]
                        .as_str()
                        .and_then(contrast::parse_hex)
                        .unwrap_or_else(|| panic!("{} has no {key}", theme["name"]))
                };
                let popover = color("popover.background");
                let texts = [color("popover.foreground"), color("muted.foreground")];
                let share = lift(popover, &texts);
                let surface = contrast::over(WHITE, share, popover);
                for text in texts {
                    let ratio = contrast::ratio(text, surface);
                    assert!(ratio >= AA, "{}: {ratio} at {share}", theme["name"]);
                }
                least = least.min(share);
                themes += 1;
            }
        }
        assert!(themes >= 8, "{themes} dark themes");
        // Lighter than the plain surface in every theme, or the list does
        // not stand out there.
        assert!(least >= 0.04, "the least lift is {least}");
    }
}
