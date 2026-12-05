//! `Select`, in MUI's outlined variant and small size.
//!
//! The closed control: the outline of a text field around the choice in
//! effect, with an arrow at its end (`Select/SelectInput.js`,
//! `NativeSelect/NativeSelectInput.js`, `OutlinedInput/OutlinedInput.js`).
//! The outline's colors are those of [`super::text_field`], which are
//! TradingAgent's, so the two controls match side by side.
//!
//! A click, Enter or Space asks for the list of choices, which is a
//! [`Menu`] that hangs under the control, as wide as it; [`menu`] builds one.
//! The owner keeps the menu's state, as for every menu.
//!
//! MUI turns the arrow upside down while the list is open. The kit's icon
//! cannot be turned, so the arrow stays as it is.
//!
//! While the list is closed, typing can choose: the letters typed in quick
//! succession pick the next choice that begins with them, as Material UI
//! 9.6.0 does (`Select/SelectInput.js`, `Select/utils/closedTypeahead.js`).
//! A select does it only when its owner asks ([`Select::typeahead`]), with
//! the labels and what to do with the choice: each key that finds a new
//! choice makes it at once, so an owner asks only where making a choice is
//! cheap, takes effect at once and gives the same result when made twice.
//! [`Typeahead`] holds the logic apart from any window. The word is
//! forgotten when the select loses the focus (`SelectInput.js`,
//! `handleBlur`). A dead key types nothing ([`typed_text`]). The list itself
//! is a [`Menu`], whose keys are in `menu`.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::motion as kit;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, Bounds, BoxShadow, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, KeyboardButton, ParentElement as _, Pixels, RenderOnce,
    SharedString, Styled as _, Window, div, point,
};

use super::base::{Base, Ink, OnClick, focus_ring};
use super::interaction;
use super::menu::{Align, Menu, MenuSection};
use super::motion::scaled;
use super::text_field::HEIGHT;
use super::tokens::{self, curve, duration, easing};
use crate::icons::{self, Glyph};
use crate::scale::px;

/// `OutlinedInput.js`, `size: 'small'`: `padding: '8.5px 14px'`.
const PADDING: f32 = 14.0;
const FONT: f32 = 16.0;
/// `NativeSelectInput.js`, outlined: `paddingRight: 32`, the room the arrow
/// takes.
const ARROW_ROOM: f32 = 32.0;
/// `NativeSelectInput.js`, `NativeSelectIcon`, outlined: `right: 7`.
const ARROW_RIGHT: f32 = 7.0;
/// `SvgIcon.js`: an icon is 24 px.
const ARROW: f32 = 24.0;
/// The icon of the choice in effect: the size and the gap of a text field's
/// start adornment (`text_field.rs`), so that the two controls match.
const ICON: f32 = 20.0;
const ICON_GAP: f32 = 8.0;
/// `OutlinedInput.js`: the outline is the text color at 23%.
const OUTLINE_OPACITY: f32 = 0.23;
/// `styles/createPalette.js`, `text.disabled`, light and dark.
const TEXT_DISABLED: (f32, f32) = (0.38, 0.5);
/// The narrowest menu: a control cut short by a narrow window still opens a
/// list its choices can be read in.
const MENU_MIN_WIDTH: f32 = 160.0;

/// How wide the menu of a select is whose control is `control` wide.
/// `SelectInput.js`: `minWidth` is the width of the control.
pub fn menu_width(control: f32) -> f32 {
    control.max(MENU_MIN_WIDTH)
}

/// The list of choices of a select, under the control at `anchor`: its
/// rows, in one group or several, as the caller made them. The row of the
/// choice in effect is the one made `selected`.
pub fn menu(
    id: impl Into<SharedString>,
    anchor: Bounds<Pixels>,
    focus: &FocusHandle,
    sections: impl IntoIterator<Item = MenuSection>,
) -> Menu {
    sections.into_iter().fold(
        Menu::new(id, anchor, focus)
            .align(Align::Start)
            .width(menu_width(anchor.size.width / px(1.))),
        Menu::section,
    )
}

/// `SelectInput.js`, `TYPEAHEAD_RESET_MS`: a pause this long ends the word
/// typed so far.
const TYPEAHEAD_RESET: Duration = Duration::from_millis(750);

/// What a key did on a closed select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    /// Not a key for typeahead; the control handles it as usual.
    Ignored,
    /// Taken by typeahead, which chose nothing new.
    Taken,
    /// Taken by typeahead, which chose this choice (its place among all the
    /// labels given).
    Chose(usize),
}

/// The word typed on a closed select, and where its search began.
/// `SelectInput.js`, `handleClosedTypeahead`.
#[derive(Debug, Default)]
pub struct Typeahead {
    buffer: String,
    /// Where the search starts after: the choice in effect when the word
    /// began, or the one the last repeated letter matched. A place among the
    /// choices that have a label.
    previous: Option<usize>,
    matched: Option<usize>,
    last: Option<Instant>,
}

impl Typeahead {
    fn expired(&self, now: Instant) -> bool {
        self.last
            .is_none_or(|last| now.saturating_duration_since(last) > TYPEAHEAD_RESET)
    }

    /// Forget the word.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether the select has the focus. A select that has lost it forgets
    /// the word (`SelectInput.js`, `handleBlur`), so that a space typed
    /// after the focus comes back opens the list.
    pub fn follow_focus(&mut self, focused: bool) {
        if !focused && !self.buffer.is_empty() {
            self.reset();
        }
    }

    /// Whether a word is being typed: a space then belongs to it, and does
    /// not open the list.
    pub fn active(&self, now: Instant) -> bool {
        !self.buffer.is_empty() && !self.expired(now)
    }

    /// A key typed at `now`, as the text it makes (`key_char`), on a select
    /// that offers `labels` and has `selected` in effect.
    pub fn press(
        &mut self,
        typed: &str,
        labels: &[SharedString],
        selected: Option<usize>,
        now: Instant,
    ) -> Typed {
        if self.expired(now) {
            self.reset();
        }
        let mut chars = typed.chars();
        let (Some(key), None) = (chars.next(), chars.next()) else {
            return Typed::Ignored;
        };
        let space = key == ' ';
        if space && self.buffer.is_empty() {
            return Typed::Ignored;
        }
        // `getTypeaheadOptions`: a choice with no label is not searched.
        let searchable: Vec<(usize, String)> = labels
            .iter()
            .enumerate()
            .map(|(place, label)| (place, label.trim().to_lowercase()))
            .filter(|(_, label)| !label.is_empty())
            .collect();
        if searchable.is_empty() {
            if !space {
                self.reset();
            }
            return Typed::Taken;
        }
        if self.buffer.is_empty() {
            self.previous = selected
                .and_then(|selected| searchable.iter().position(|(place, _)| *place == selected));
        }
        let key: String = key.to_lowercase().collect();
        // `canCycleRepeatedCharacter`: the same letter again steps on to the
        // next choice that begins with it, unless a label begins with it twice.
        let doubled = searchable.iter().any(|(_, label)| {
            let mut letters = label.chars();
            letters
                .next()
                .zip(letters.next())
                .is_some_and(|(first, second)| first == second && key.starts_with(first))
        });
        if self.buffer == key && !doubled {
            self.buffer.clear();
            self.previous = self.matched;
        }
        self.buffer.push_str(&key);
        self.last = Some(now);
        let start = self.previous.map_or(0, |previous| previous + 1);
        // `getMatchingOptionIndex`: from `start`, wrapping round.
        let found = (0..searchable.len())
            .map(|offset| (start + offset) % searchable.len())
            .find(|index| searchable[*index].1.starts_with(&self.buffer));
        match found {
            Some(index) => {
                self.matched = Some(index);
                let place = searchable[index].0;
                if Some(place) == selected {
                    Typed::Taken
                } else {
                    Typed::Chose(place)
                }
            }
            None => {
                if !space {
                    self.reset();
                }
                Typed::Taken
            }
        }
    }
}

/// The text a key types for typeahead, or `None` for a key that types
/// nothing. `SelectInput.js` leaves out a key held with Ctrl, Alt or Meta
/// (and AltGr, which Windows reports as Ctrl and Alt), a composition, and a
/// key whose `event.key` is not one character, as a dead key's is "Dead".
///
/// GPUI on Windows gives a dead key its mark as `key_char` ("^", "´") and
/// sets `prefer_character_input` (`process_key` in gpui-pre-windows'
/// `events.rs`: `ToUnicode` returns less than 0). With no Ctrl, Alt or
/// Windows key held nothing else sets it there, so it marks the dead key
/// (GPUI also sets it on a key it replays after a binding of several keys
/// fails to complete, `Window::replay_pending_input`, which a host without
/// such bindings never meets). An
/// IME does not compose on a select: GPUI takes the IME from the window
/// while the focused element registers no text input (`update_ime_enabled`,
/// same file), and a composed text goes only to such an input, never as a
/// key down.
pub fn typed_text(event: &KeyDownEvent) -> Option<&str> {
    let modifiers = event.keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || event.prefer_character_input {
        return None;
    }
    event.keystroke.key_char.as_deref()
}

/// What choosing a choice with a key does: it is given the choice's place.
type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The labels a closed select searches while it is typed on, and what to do
/// with the choice found.
struct Search {
    labels: Vec<SharedString>,
    selected: Option<usize>,
    on_choose: OnChoose,
}

/// A setting with a few named values, one of them in effect.
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    value: SharedString,
    icon: Option<(Glyph, Option<Hsla>)>,
    open: bool,
    disabled: bool,
    on_click: Option<OnClick>,
    search: Option<Search>,
}

impl Select {
    /// `value` is the label of the choice in effect.
    pub fn new(id: impl Into<ElementId>, value: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            icon: None,
            open: false,
            disabled: false,
            on_click: None,
            search: None,
        }
    }

    /// Let typing choose while the list is closed; without this a select
    /// leaves typed keys alone. `labels` are the labels of all the choices,
    /// in the order of the list, and `selected` the place of the one in
    /// effect; `on_choose` is called with the place of the one typing found.
    ///
    /// It is called on every key that finds another choice, so "dark"
    /// typed quickly can choose three in a row. Ask for this only where a
    /// choice is cheap, takes effect before the next key and gives the same
    /// result when made twice: a choice that starts a request whose answer
    /// comes back later, in any order, can leave the setting on one choice
    /// and the control on another.
    pub fn typeahead(
        mut self,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: Option<usize>,
        on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.search = Some(Search {
            labels: labels.into_iter().map(Into::into).collect(),
            selected,
            on_choose: Rc::new(on_choose),
        });
        self
    }

    /// The icon of the choice in effect, before its label, as its row in
    /// the list has it. `tint` is its color; without one it takes the color
    /// of the arrow.
    pub fn icon(mut self, icon: Glyph, tint: Option<Hsla>) -> Self {
        self.icon = Some((icon, tint));
        self
    }

    /// Whether its list is open: the control then looks focused.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called when the list of choices is asked for.
    pub fn on_click(
        mut self,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }

    /// Whether typed keys choose: only on a closed, enabled select whose
    /// owner asked for it ([`typeahead`](Self::typeahead)).
    fn takes_typing(&self) -> bool {
        self.search.is_some() && !self.disabled && !self.open
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = Base::new(&self.id, self.disabled, window, cx);
        let typed = window.use_keyed_state((self.id.clone(), "typeahead"), cx, |_, _| {
            Typeahead::default()
        });
        // The focus moving away ends a word. A move of the focus refreshes
        // the window, and GPUI draws a refreshed window before it hands on
        // the next key (`Window::focus`, `Window::dispatch_key_event`), so
        // the word is gone before a key can reach the select again.
        let has_focus = base.handle(cx).is_focused(window);
        typed.update(cx, |typed, _| typed.follow_focus(has_focus));
        let takes_typing = self.takes_typing();
        let theme = cx.theme();
        let dark = theme.is_dark();
        let states = tokens::states(dark);
        let (radius, primary, foreground) = (theme.radius, theme.primary, theme.foreground);
        let active = self.open || base.focused;

        let outline_to = if self.disabled {
            // `OutlinedInput.js`, disabled: `action.disabled`.
            foreground.opacity(states.disabled)
        } else if active {
            primary
        } else if base.hovered {
            primary.opacity(interaction::current(cx).outline_hover)
        } else {
            foreground.opacity(OUTLINE_OPACITY)
        };
        let policy =
            || kit::Transition::new(scaled(duration::SHORTER)).ease(easing(curve::EASE_OUT));
        let outline = kit::transition(
            (self.id.clone(), "outline"),
            outline_to,
            policy(),
            window,
            cx,
        );
        // As on a text field: a second pixel inside, not a thicker border,
        // so the text does not move.
        let second_to = if active && !self.disabled {
            primary
        } else {
            primary.opacity(0.0)
        };
        let second = kit::transition((self.id.clone(), "second"), second_to, policy(), window, cx);

        let text = if self.disabled {
            let opacity = if dark {
                TEXT_DISABLED.1
            } else {
                TEXT_DISABLED.0
            };
            foreground.opacity(opacity)
        } else {
            foreground
        };
        // `palette.action.active`: white on dark, black at 54% on light.
        let arrow = if self.disabled {
            foreground.opacity(states.disabled)
        } else if dark {
            foreground
        } else {
            foreground.opacity(0.54)
        };

        let mut shadows = vec![BoxShadow {
            color: second,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: true,
        }];
        if base.focused && !self.open {
            shadows.push(focus_ring(primary));
        }

        let element = h_flex()
            .id(self.id)
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .pl(px(PADDING))
            .pr(px(ARROW_ROOM))
            .items_center()
            .rounded(radius)
            .border_1()
            .border_color(outline)
            .shadow(shadows)
            .text_color(text)
            .text_size(px(FONT))
            .gap(px(ICON_GAP))
            .when_some(self.icon, |select, (icon, tint)| {
                // A disabled select fades its icon with its text.
                let color = tint.filter(|_| !self.disabled).unwrap_or(arrow);
                select.child(Icon::new(icon).with_size(px(ICON)).text_color(color))
            })
            .child(div().flex_1().min_w_0().truncate().child(self.value))
            .child(
                div()
                    .absolute()
                    .right(px(ARROW_RIGHT))
                    .top(px((HEIGHT - ARROW) / 2.0))
                    .child(
                        Icon::new(icons::DROP_DOWN)
                            .with_size(px(ARROW))
                            .text_color(arrow),
                    ),
            )
            .when(self.disabled, |select| select.cursor_default());
        // A select does not ripple: it is an input, not a button.
        let ink = Ink {
            radius: radius / px(1.),
            centered: false,
            color: foreground.opacity(0.0),
        };
        // Opening the list ends a word, and a space typed inside one does not
        // open it (`SelectInput.js`: a space with a word under way is a letter).
        let on_click = self.on_click.map(|on_click| {
            let typed = typed.clone();
            Rc::new(
                move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                    let space = matches!(
                        event,
                        ClickEvent::Keyboard(key) if key.button == KeyboardButton::Space
                    );
                    if space && typed.read(cx).active(Instant::now()) {
                        return;
                    }
                    typed.update(cx, |typed, _| typed.reset());
                    on_click(event, window, cx);
                },
            ) as OnClick
        });
        let element = base.attach(element, ink, self.disabled, on_click, cx);
        match self.search.filter(|_| takes_typing) {
            Some(search) => element.on_key_down(move |event: &KeyDownEvent, window, cx| {
                let Some(text) = typed_text(event) else {
                    return;
                };
                let outcome = typed.update(cx, |typed, _| {
                    typed.press(text, &search.labels, search.selected, Instant::now())
                });
                match outcome {
                    Typed::Ignored => {}
                    Typed::Taken => cx.stop_propagation(),
                    Typed::Chose(place) => {
                        cx.stop_propagation();
                        (search.on_choose)(place, window, cx);
                    }
                }
            }),
            None => element,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{Keystroke, Modifiers};

    #[test]
    fn the_menu_is_as_wide_as_its_control() {
        assert_eq!(menu_width(280.0), 280.0);
        assert_eq!(menu_width(420.5), 420.5);
        // A control squeezed by a narrow window still opens a readable list.
        assert_eq!(menu_width(90.0), MENU_MIN_WIDTH);
    }

    fn labels(names: &[&str]) -> Vec<SharedString> {
        names
            .iter()
            .map(|name| SharedString::from(name.to_string()))
            .collect()
    }

    /// Types `text` one key at a time, 100 ms apart, from `start`, and gives
    /// what each key did. The choice made is in effect for the next key, as
    /// the owner would have it.
    fn type_in(
        typeahead: &mut Typeahead,
        text: &str,
        labels: &[SharedString],
        mut selected: Option<usize>,
        start: Instant,
    ) -> Vec<Typed> {
        text.chars()
            .enumerate()
            .map(|(step, key)| {
                let at = start + Duration::from_millis(100 * step as u64);
                let typed = typeahead.press(&key.to_string(), labels, selected, at);
                if let Typed::Chose(place) = typed {
                    selected = Some(place);
                }
                typed
            })
            .collect()
    }

    #[test]
    fn a_letter_chooses_the_next_label_that_begins_with_it() {
        let labels = labels(&["Apple", "Banana", "Blueberry", "Cherry"]);
        let mut typeahead = Typeahead::default();
        let now = Instant::now();
        assert_eq!(
            type_in(&mut typeahead, "c", &labels, Some(0), now),
            [Typed::Chose(3)]
        );
    }

    #[test]
    fn letters_typed_together_narrow_the_search() {
        let labels = labels(&["Apple", "Banana", "Blueberry", "Cherry"]);
        let mut typeahead = Typeahead::default();
        // "b" finds Banana, "l" then wants "bl": Blueberry.
        assert_eq!(
            type_in(&mut typeahead, "bl", &labels, Some(0), Instant::now()),
            [Typed::Chose(1), Typed::Chose(2)]
        );
    }

    #[test]
    fn the_same_letter_again_steps_to_the_next_label() {
        let labels = labels(&["Apple", "Banana", "Blueberry", "Cherry"]);
        let mut typeahead = Typeahead::default();
        let now = Instant::now();
        assert_eq!(
            type_in(&mut typeahead, "b", &labels, Some(0), now),
            [Typed::Chose(1)]
        );
        // The owner now has Banana in effect; "b" again goes on to Blueberry.
        assert_eq!(
            typeahead.press("b", &labels, Some(1), now + Duration::from_millis(100)),
            Typed::Chose(2)
        );
        // And once more round the list, back to Banana.
        assert_eq!(
            typeahead.press("b", &labels, Some(2), now + Duration::from_millis(200)),
            Typed::Chose(1)
        );
    }

    #[test]
    fn a_label_that_begins_with_a_letter_twice_is_typed_not_cycled() {
        let labels = labels(&["Aardvark", "Bee", "Zoo"]);
        let mut typeahead = Typeahead::default();
        // "a", "a": the second is part of "aa", which Aardvark matches, so
        // nothing changes from it.
        let typed = type_in(&mut typeahead, "aa", &labels, Some(1), Instant::now());
        assert_eq!(typed, [Typed::Chose(0), Typed::Taken]);
    }

    #[test]
    fn a_pause_starts_a_new_word() {
        let labels = labels(&["Apple", "Banana", "Blueberry", "Cherry"]);
        let mut typeahead = Typeahead::default();
        let now = Instant::now();
        assert_eq!(typeahead.press("b", &labels, Some(0), now), Typed::Chose(1));
        assert!(typeahead.active(now + Duration::from_millis(700)));
        assert!(!typeahead.active(now + Duration::from_millis(800)));
        // After the pause "l" is a word of its own, which nothing begins with.
        assert_eq!(
            typeahead.press("l", &labels, Some(1), now + Duration::from_millis(800)),
            Typed::Taken
        );
        assert!(!typeahead.active(now + Duration::from_millis(900)));
    }

    #[test]
    fn a_space_belongs_to_a_word_under_way_and_opens_the_list_otherwise() {
        let labels = labels(&["Light", "Dark", "Dark blue"]);
        let mut typeahead = Typeahead::default();
        let now = Instant::now();
        assert_eq!(typeahead.press(" ", &labels, Some(0), now), Typed::Ignored);
        let typed = type_in(&mut typeahead, "dark ", &labels, Some(0), now);
        assert_eq!(typed[3], Typed::Taken);
        // "dark " matches only "Dark blue".
        assert_eq!(typed[4], Typed::Chose(2));
    }

    #[test]
    fn the_choice_in_effect_is_not_chosen_again() {
        let labels = labels(&["Apple", "Banana"]);
        let mut typeahead = Typeahead::default();
        assert_eq!(
            typeahead.press("b", &labels, Some(1), Instant::now()),
            Typed::Taken
        );
    }

    #[test]
    fn a_key_that_is_not_one_letter_is_not_for_typeahead() {
        let labels = labels(&["Apple"]);
        let mut typeahead = Typeahead::default();
        for text in ["", "ab", "enter"] {
            assert_eq!(
                typeahead.press(text, &labels, None, Instant::now()),
                Typed::Ignored,
                "{text:?}"
            );
        }
    }

    #[test]
    fn losing_the_focus_forgets_the_word() {
        let labels = labels(&["Light", "Dark", "Dark blue"]);
        let mut typeahead = Typeahead::default();
        let now = Instant::now();
        assert_eq!(typeahead.press("d", &labels, Some(0), now), Typed::Chose(1));
        // Still focused: the word stays, and a space belongs to it.
        typeahead.follow_focus(true);
        assert!(typeahead.active(now + Duration::from_millis(100)));
        // Shift+Tab away and Tab back within the pause: the word is gone,
        // and a space opens the list again.
        typeahead.follow_focus(false);
        typeahead.follow_focus(true);
        let soon = now + Duration::from_millis(200);
        assert!(!typeahead.active(soon));
        assert_eq!(typeahead.press(" ", &labels, Some(1), soon), Typed::Ignored);
        // And "d" starts a new word from the choice in effect, not "dd".
        assert_eq!(
            typeahead.press("d", &labels, Some(1), soon),
            Typed::Chose(2)
        );
    }

    fn key(key_char: Option<&str>, modifiers: Modifiers, dead: bool) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: Keystroke {
                modifiers,
                key: "x".into(),
                key_char: key_char.map(Into::into),
            },
            is_held: false,
            prefer_character_input: dead,
        }
    }

    #[test]
    fn a_plain_key_types_its_character() {
        let shifted = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        assert_eq!(
            typed_text(&key(Some("d"), Modifiers::default(), false)),
            Some("d")
        );
        assert_eq!(typed_text(&key(Some("D"), shifted, false)), Some("D"));
        assert_eq!(
            typed_text(&key(Some("é"), Modifiers::default(), false)),
            Some("é")
        );
    }

    #[test]
    fn a_dead_key_a_modified_key_and_a_key_with_no_text_type_nothing() {
        // A dead key: Windows gives its mark, flagged as character input.
        assert_eq!(
            typed_text(&key(Some("^"), Modifiers::default(), true)),
            None
        );
        assert_eq!(
            typed_text(&key(Some("´"), Modifiers::default(), true)),
            None
        );
        for modifiers in [
            Modifiers {
                control: true,
                ..Modifiers::default()
            },
            Modifiers {
                alt: true,
                ..Modifiers::default()
            },
            Modifiers {
                platform: true,
                ..Modifiers::default()
            },
            // AltGr, as Windows reports it.
            Modifiers {
                control: true,
                alt: true,
                ..Modifiers::default()
            },
        ] {
            assert_eq!(
                typed_text(&key(Some("d"), modifiers, false)),
                None,
                "{modifiers:?}"
            );
        }
        assert_eq!(typed_text(&key(None, Modifiers::default(), false)), None);
    }

    #[test]
    fn a_select_takes_typing_only_when_its_owner_asks_and_its_list_is_closed() {
        let asked =
            || Select::new("theme", "Light").typeahead(["Light", "Dark"], Some(0), |_, _, _| {});
        // Not asked: typed letters are left alone, as a select that changes
        // a setting through a slow request needs.
        assert!(!Select::new("model", "a").takes_typing());
        assert!(asked().takes_typing());
        // The open list has keys of its own, and a disabled select takes none.
        assert!(!asked().open(true).takes_typing());
        assert!(!asked().disabled(true).takes_typing());
    }

    #[test]
    fn a_select_with_no_labels_takes_the_key_and_chooses_nothing() {
        let mut typeahead = Typeahead::default();
        assert_eq!(
            typeahead.press("a", &[], None, Instant::now()),
            Typed::Taken
        );
    }

    #[test]
    fn the_arrow_has_its_room_at_the_end() {
        // The arrow, 7 px from the edge, ends one pixel inside the room kept
        // for it.
        assert_eq!(ARROW_ROOM - (ARROW_RIGHT + ARROW), 1.0);
        // It sits on the middle line of the control.
        assert_eq!((HEIGHT - ARROW) / 2.0 + ARROW / 2.0, HEIGHT / 2.0);
        // A select is as tall as a text field, so the two line up in a row.
        assert_eq!(HEIGHT, 40.0);
    }
}
