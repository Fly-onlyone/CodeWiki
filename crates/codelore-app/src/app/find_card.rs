use crate::*;

impl AppView {
    /// Ctrl+F: open the find bar over the note, or the editor's preview, and
    /// put the focus in it, with the text selected in the note when it is
    /// one short line; with no such selection, the query kept from the last
    /// time is selected, so typing replaces it. With the bar open already,
    /// the focus goes back to its field, its text selected, and the place
    /// among the matches is kept.
    /// On a page that is no note, or under the palette, the diagram viewer
    /// or a menu, it does nothing.
    pub(crate) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layer_open() {
            return;
        }
        let Some(body) = self.body_state().cloned() else {
            return;
        };
        if self.find_open {
            self.find_input.update(cx, |input, cx| {
                input.focus(window, cx);
                input.select_all(window, cx);
            });
            cx.notify();
            return;
        }
        let selected = body.read(cx).selected_text();
        let selected = selected.trim();
        let prefill = (!selected.is_empty()
            && !selected.contains('\n')
            && selected.chars().count() <= FIND_PREFILL)
            .then(|| selected.to_string());
        self.find_open = true;
        self.find_input.update(cx, |input, cx| {
            let prefilled = prefill.is_some();
            if let Some(text) = prefill {
                input.set_value(text, window, cx);
            }
            input.focus(window, cx);
            // The bar keeps the last query when it is closed. With nothing
            // taken from the note, select it, so that typing replaces it, as
            // in a browser or in VS Code.
            if !prefilled {
                input.select_all(window, cx);
            }
        });
        self.find_seen = None;
        self.space_for_find(cx);
        self.refresh_find(cx);
        cx.notify();
    }

    /// Close the find bar, take its marks off the note and the preview, and
    /// give the focus back to the page.
    pub(crate) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        self.finder.clear();
        self.find_seen = None;
        let views = [
            self.reader.as_ref().map(|reader| reader.state.clone()),
            self.editing.as_ref().map(|editing| editing.preview.clone()),
        ];
        for view in views.into_iter().flatten() {
            view.update(cx, |state, cx| state.clear_range_highlights(cx));
        }
        self.space_for_find(cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Search the note's view for the find bar's text, when the note, the
    /// view, its text or the query changed since the last search: at the
    /// first match for another note or query, at the same one for the same
    /// note's text built again (a diagram drawn, a reload in a new view).
    /// Marks every match, the current one apart, and brings the current one
    /// into view when it is new, when the view is new, or when the text,
    /// parsed off the UI thread for a long note, has just arrived.
    pub(crate) fn refresh_find(&mut self, cx: &mut Context<Self>) {
        if !self.find_open {
            return;
        }
        let Some(body) = self.body_state().cloned() else {
            return;
        };
        let note = match &self.page {
            Page::Note { path, .. } => path.clone(),
            _ => String::new(),
        };
        let text = body.read(cx).rendered_text();
        let query = self.find_input.read(cx).value().to_string();
        let view = body.entity_id();
        let seen = self.find_seen.as_ref();
        let same_search = seen.is_some_and(|seen| seen.note == note && seen.query == query);
        let same_view = seen.is_some_and(|seen| seen.view == view);
        if same_search && same_view && seen.is_some_and(|seen| seen.text == text) {
            return;
        }
        // A note over 4 KB is parsed off the UI thread, and its new view
        // renders nothing until the parse lands: no answer yet. The place
        // among the same note's matches waits for it; another note's
        // counter says nothing meanwhile rather than "No results".
        if text.source().is_empty() {
            if !same_search {
                self.finder.wait();
            }
            return;
        }
        let reveal = if same_search {
            self.finder.search_again(text.as_str(), &query) || !same_view
        } else {
            self.finder.search(text.as_str(), &query);
            true
        };
        self.find_seen = Some(FindSeen {
            note,
            view,
            text,
            query,
        });
        self.mark_finds(&body, reveal, cx);
    }

    /// Enter and Shift+Enter in the find bar, and its arrows: on to the
    /// next match, or back to the previous one.
    pub(crate) fn find_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(body) = self.body_state().cloned() else {
            return;
        };
        if forward {
            self.finder.next();
        } else {
            self.finder.previous();
        }
        self.mark_finds(&body, true, cx);
    }

    /// Mark the finder's matches in `body`, the current one apart, and, when
    /// `reveal`, scroll the current one into view.
    pub(crate) fn mark_finds(
        &self,
        body: &Entity<TextViewState>,
        reveal: bool,
        cx: &mut Context<Self>,
    ) {
        let under = glass::tinted_pane(cx.theme().background, cx);
        let theme = cx.theme();
        let (yellow, red, dark) = (theme.yellow, theme.red, theme.is_dark());
        let look = mui::interaction::current(cx);
        let (any, at) = (
            other_find_wash(yellow, &look),
            current_find_wash(yellow, red, under, &look, dark),
        );
        let current = self.finder.at();
        let marks: Vec<RangeHighlight> = self
            .finder
            .matches()
            .iter()
            .enumerate()
            .map(|(ix, range)| {
                RangeHighlight::new(range.clone(), if Some(ix) == current { at } else { any })
            })
            .collect();
        let shown = self.finder.current().filter(|_| reveal);
        body.update(cx, |state, cx| {
            // The find card is drawn over the top of the note.
            state.set_reveal_inset(px(FIND_REVEAL_INSET));
            if marks.is_empty() {
                state.clear_range_highlights(cx);
            } else if let Err(e) = state.set_range_highlights(marks, cx) {
                log::warn!("find in note: {e}");
            }
            if let Some(range) = shown
                && let Err(e) = state.reveal_range(range, cx)
            {
                log::warn!("find in note: {e}");
            }
        });
        cx.notify();
    }

    /// Whether Escape, which nothing under the focus took, closes the find
    /// bar: it is open and no layer above it is (the palette, the diagram
    /// viewer, a menu or the search field's suggestions keep their own).
    pub(crate) fn find_takes_escape(&self) -> bool {
        self.find_open && !self.layer_open() && !self.suggestions.is_open()
    }

    /// Whether the find bar's field has the focus.
    pub(crate) fn find_focused(&self, window: &Window, cx: &App) -> bool {
        self.find_open && self.find_input.read(cx).focus_handle(cx).is_focused(window)
    }

    /// Before a frame: the find bar closes on a page that is no note, the
    /// view it searches has room above its start, and it searches again
    /// when the note's view or its text changed.
    pub(crate) fn sync_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find_open && self.body_state().is_none() {
            let had_focus = self.find_focused(window, cx);
            self.find_open = false;
            self.finder.clear();
            self.find_seen = None;
            if had_focus {
                window.focus(&self.focus, cx);
            }
        }
        // Before the search, so that a reveal scrolls in the spaced view.
        self.space_for_find(cx);
        if !self.find_open {
            return;
        }
        let before = self
            .find_seen
            .as_ref()
            .map(|seen| (seen.view, seen.text.clone()));
        self.refresh_find(cx);
        let after = self
            .find_seen
            .as_ref()
            .map(|seen| (seen.view, seen.text.clone()));
        if before != after {
            // Marked while the frame is built: make sure one follows.
            doc_view::notify_after_draw(cx.entity_id(), cx);
        }
    }

    /// Give the view find searches room above its start as tall as the find
    /// bar, as VS Code does: at the very top of a note its title would stay
    /// under the bar, since a view cannot scroll above its start. The view
    /// that had the room, when find closes or the body is another view (a
    /// new note, Edit mode entered or left), gives it back. Nothing on
    /// screen moves when it changes hands.
    pub(crate) fn space_for_find(&mut self, cx: &mut Context<Self>) {
        let wanted = self.body_state().filter(|_| self.find_open).cloned();
        let had = self.find_spaced.as_ref().and_then(WeakEntity::upgrade);
        if had.as_ref().map(Entity::entity_id) == wanted.as_ref().map(Entity::entity_id) {
            return;
        }
        for (view, space) in [(had, 0.0), (wanted.clone(), FIND_REVEAL_INSET)] {
            if let Some(view) = view {
                view.update(cx, |state, cx| state.set_top_space(px(space), cx));
                // Changed while the frame is built: make sure one follows.
                doc_view::notify_after_draw(view.entity_id(), cx);
            }
        }
        self.find_spaced = wanted.map(|view| view.downgrade());
    }

    /// The find bar: a small card in the top right corner of the page that
    /// floats over the note, so that it never moves the text. It holds the
    /// field, the counter, the previous and next match, and close. Put it in
    /// a `relative` box that is the page, `host_width` wide: it keeps clear
    /// of the page's scrollbar and never leaves that box. In a narrow one
    /// its field shrinks, then the two step buttons go, then the counter
    /// (`find_card`); Enter and Shift+Enter still step.
    pub(crate) fn find_bar(&self, host_width: f32, cx: &mut Context<Self>) -> Div {
        let query = self.find_input.read(cx).value().to_string();
        let none = self.finder.matches().is_empty();
        let parts = find_card(host_width - FIND_CARD_TOP - FIND_CARD_RIGHT);
        let card = surfaces::paper(FIND_ELEVATION, cx)
            .flex_row()
            .px_2()
            .py_1()
            .gap_1()
            .items_center()
            // Its field's width would be the least it shrinks to, so it is
            // told its least: the field's, with the rest at its own size.
            .min_w(px(parts.min_width()))
            // The card takes its mouse events: they do not reach the note.
            .occlude()
            .child(
                div()
                    .w(px(FIND_FIELD_WIDTH))
                    .min_w(px(parts.field_min))
                    .flex_shrink(1.)
                    .child(TextField::new("find-in-note", &self.find_input).icon(icons::SEARCH)),
            )
            .when(parts.counter, |card| {
                card.child(
                    surfaces::text(Variant::Body2, self.finder.label(&query))
                        .min_w(px(FIND_COUNTER_WIDTH))
                        .flex_none()
                        .px_1()
                        .text_color(cx.theme().muted_foreground),
                )
            })
            .when(parts.steps, |card| {
                card.child(
                    IconButton::new("find-previous", icons::FIND_PREVIOUS)
                        .tooltip("Previous match (Shift+Enter)")
                        .small()
                        .disabled(none)
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(false, cx))),
                )
                .child(
                    IconButton::new("find-next", icons::FIND_NEXT)
                        .tooltip("Next match (Enter)")
                        .small()
                        .disabled(none)
                        .on_click(cx.listener(|this, _, _, cx| this.find_step(true, cx))),
                )
            })
            .child(
                IconButton::new("find-close", icons::CLOSE)
                    .tooltip("Close (Escape)")
                    .small()
                    .on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx))),
            );
        // The strip the card sits in spans the page between its margins and
        // has no events of its own, so only the card is in the way. The card
        // ends at its right and is told a least width that fits in it.
        h_flex()
            .absolute()
            .top(px(FIND_CARD_TOP))
            .left(px(FIND_CARD_TOP))
            .right(px(FIND_CARD_RIGHT))
            .justify_end()
            .child(card)
    }
}

/// How much of the theme's red is mixed into its yellow for the wash of the
/// match find in note is at, on a dark theme: an orange, as browsers mark
/// the current match among yellow ones.
const CURRENT_FIND_RED: f32 = 0.7;
/// The lightness and the strength of that orange on a dark theme, found
/// with the contrast test on 2026-12-17: a link on it keeps 4.77:1 at the
/// least (Gruvbox Dark), and it sits 0.22 from the other matches' wash at
/// the least (Everforest Dark, Nord). The amber of gpui-mui's
/// `found_current_tone` had the lightness of the other matches' wash and
/// differed only in how strong its yellow was; a half-red orange laid at
/// 0.90 was still read as one of the others in the guest's pictures.
const DARK_CURRENT_FIND: (f32, f32) = (0.26, 1.0);

/// The wash behind the other matches of find in note: the theme's yellow at
/// gpui-mui's found tone, laid translucent so that it adds to the fill under
/// the match. On the page it gives gpui-mui's `found_wash`. Made opaque for
/// the page, it took the color of a quote's fill, and a match in a quote did
/// not show (VM test 2026-12-17).
pub(crate) fn other_find_wash(yellow: Hsla, look: &mui::interaction::Interaction) -> Hsla {
    Hsla {
        l: look.found_tone,
        a: look.found,
        ..yellow
    }
}

/// The wash behind the match find in note is at, on the opaque surface
/// `under`: on a dark theme an orange made of the theme's `yellow` and
/// `red`, which stands apart from the yellow of the other matches by its
/// hue; on a light theme gpui-mui's own, a stronger yellow, which stands
/// apart enough there.
pub(crate) fn current_find_wash(
    yellow: Hsla,
    red: Hsla,
    under: Hsla,
    look: &mui::interaction::Interaction,
    dark: bool,
) -> Hsla {
    if !dark {
        return mui::interaction::found_wash(yellow, under, look, true);
    }
    let orange = Hsla { a: 1.0, ..yellow }.blend(Hsla {
        a: CURRENT_FIND_RED,
        ..red
    });
    let (tone, strength) = DARK_CURRENT_FIND;
    let look = mui::interaction::Interaction {
        found_current_tone: tone,
        found_current: strength,
        ..*look
    };
    mui::interaction::found_wash(orange, under, &look, true)
}

/// The longest text selected in the note that opens find in note with it.
pub(crate) const FIND_PREFILL: usize = 200;
/// The find bar's field, and the room its counter keeps, in design units.
pub(crate) const FIND_FIELD_WIDTH: f32 = 280.0;
pub(crate) const FIND_COUNTER_WIDTH: f32 = 72.0;

/// How far the find field shrinks before the card gives up a part: its
/// icon and a word of seven letters still fit (at 120 the seventh was cut).
pub(crate) const FIND_FIELD_MIN_WIDTH: f32 = 150.0;
/// The least the find field shrinks to, with only close beside it: its icon
/// and two or three letters.
pub(crate) const FIND_FIELD_LEAST: f32 = 80.0;
/// A small icon button of gpui-mui: its padding on both sides of the icon.
pub(crate) const FIND_ICON_BUTTON: f32 = 28.0;
/// The find card's border and padding, left and right together.
pub(crate) const FIND_CARD_FRAME: f32 = 2.0 + 16.0;
/// The gap between two parts of the find card.
pub(crate) const FIND_CARD_GAP: f32 = 4.0;

/// What the find card holds beside its field and close, and how far its
/// field shrinks, in the room it has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FindCard {
    /// The counter, "3/12".
    pub(crate) counter: bool,
    /// The buttons for the previous and the next match.
    pub(crate) steps: bool,
    /// The least width of the field.
    pub(crate) field_min: f32,
}

impl FindCard {
    /// The width of everything but the field: the border and padding, close,
    /// the parts held, and a gap before each.
    pub(crate) fn rest(counter: bool, steps: bool) -> f32 {
        let part = |held: bool, width: f32| if held { FIND_CARD_GAP + width } else { 0.0 };
        FIND_CARD_FRAME
            + part(counter, FIND_COUNTER_WIDTH)
            + part(steps, 2.0 * FIND_ICON_BUTTON + FIND_CARD_GAP)
            + part(true, FIND_ICON_BUTTON)
    }

    /// The least width of the card: its field at its least and the rest.
    pub(crate) fn min_width(self) -> f32 {
        self.field_min + Self::rest(self.counter, self.steps)
    }
}

/// The find card for `room` design units between the margins of its page, so
/// that it never reaches out of the page, over the pane beside it. With room
/// to spare it holds every part and the field shrinks, down to
/// `FIND_FIELD_MIN_WIDTH`. With less it gives up the two step buttons, whose
/// keys still work, then the counter, which says where those keys are and
/// when nothing is found, so it stays longer; then the field shrinks
/// further, down to `FIND_FIELD_LEAST`.
pub(crate) fn find_card(room: f32) -> FindCard {
    for (counter, steps) in [(true, true), (true, false)] {
        if room >= FindCard::rest(counter, steps) + FIND_FIELD_MIN_WIDTH {
            return FindCard {
                counter,
                steps,
                field_min: FIND_FIELD_MIN_WIDTH,
            };
        }
    }
    FindCard {
        counter: false,
        steps: false,
        field_min: (room - FindCard::rest(false, false))
            .clamp(FIND_FIELD_LEAST, FIND_FIELD_MIN_WIDTH),
    }
}
/// The shadow of the find card, as the menus' (gpui-mui `surfaces::paper`).
pub(crate) const FIND_ELEVATION: usize = 8;
/// How far the find card is from the top of the page, and from its left
/// edge when the pane is narrow.
pub(crate) const FIND_CARD_TOP: f32 = 8.0;
/// How far it is from the right edge: the page's scrollbar is 16 wide, and
/// the card keeps 8 clear of it.
pub(crate) const FIND_CARD_RIGHT: f32 = 24.0;
/// How far below the top of the note a revealed match is kept: clear of the
/// find card, which is its top gap, the field (the tallest part), its
/// vertical padding and border, and 8 of air. The room above the note's
/// start while find is open is as tall.
pub(crate) const FIND_REVEAL_INSET: f32 = FIND_CARD_TOP + mui::text_field::HEIGHT + 8.0 + 2.0 + 8.0;
