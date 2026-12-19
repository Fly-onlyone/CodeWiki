//! The controls of a settings page as `doc_view` draws them: a row with its
//! label, help and note, a select and a secret.

use super::*;

/// What stands under a control: why it cannot be changed, or else the news
/// about its last change.
pub(super) fn under(locked: &Option<String>, note: &Option<Note>) -> Option<(String, Tone)> {
    if let Some(locked) = locked {
        return Some((locked.clone(), Tone::Neutral));
    }
    note.as_ref().map(|note| match note {
        Note::Working => ("Saving…".to_string(), Tone::Neutral),
        Note::Saved => ("Saved".to_string(), Tone::Success),
        Note::Error(error) => (error.clone(), Tone::Error),
    })
}

/// One line of small text under a control, in a tone's color.
pub(super) fn caption(text: String, tone: Tone, cx: &App) -> Div {
    surfaces::text(Variant::Caption, text)
        .mt(px(4.))
        .text_color(tone.color(cx))
}

/// How wide the control's side of a setting row is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    /// [`layout::CONTROL_WIDTH`], for a select or a field.
    Fixed,
    /// All the room the name leaves, for a value that is shown and may be
    /// long, such as a folder.
    Fill,
    /// The control's own width, for a switch: the name and help take the rest.
    Fit,
}

/// The row of one setting: its name, with a line of help under it, and its
/// control beside them.
pub(super) fn setting_row(
    label: &str,
    help: &Option<String>,
    control: impl IntoElement,
    under: Option<(String, Tone)>,
    cx: &App,
) -> AnyElement {
    row(label, help, control, under, Side::Fixed, cx)
}

/// [`setting_row`], with the choice of how wide the control's side is. The
/// name and help take the room the control leaves, and never less than
/// [`layout::LABEL_WIDTH`]: in a pane too narrow for both, the control moves
/// to a line of its own under them.
pub(super) fn row(
    label: &str,
    help: &Option<String>,
    control: impl IntoElement,
    under: Option<(String, Tone)>,
    side: Side,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    // A control is 40 px high and the name one line of 22: this puts the
    // name on the middle line of the control.
    let name_top = (text_field::HEIGHT - 14.0 * 1.57) / 2.0;
    // Under a control that is only as wide as itself, a long caption would
    // widen that side: it goes under the help instead.
    let (beside_name, beside_control) = match side {
        Side::Fit => (under, None),
        Side::Fixed | Side::Fill => (None, under),
    };
    h_flex()
        .flex_wrap()
        .items_start()
        .gap(px(layout::ROW_GAP))
        .py(px(layout::ROW_SPACING / 2.0))
        .child(
            v_flex()
                // A value that fills its side takes the room the name would.
                .flex_grow(if side == Side::Fill { 0. } else { 1. })
                .flex_basis(px(layout::LABEL_WIDTH))
                .min_w(px(layout::LABEL_WIDTH))
                .pt(px(name_top))
                .gap(px(2.))
                .child(
                    surfaces::text(Variant::Body2, label.to_string())
                        .font_weight(FontWeight::MEDIUM),
                )
                .when_some(help.clone(), |name, help| {
                    name.child(surfaces::text(Variant::Caption, help).text_color(muted))
                })
                .when_some(beside_name, |name, (text, tone)| {
                    name.child(caption(text, tone, cx))
                }),
        )
        .child(
            v_flex()
                // The control never gets wider than the row: stacked under
                // the name in a narrow pane, a fixed 360 ran out of its card.
                .max_w_full()
                .map(|column| match side {
                    // A basis and a floor, not zero: with a basis of zero the
                    // control never wrapped and took the leftovers.
                    Side::Fill => column
                        .flex_grow(1.)
                        .flex_basis(px(layout::FILL_MIN))
                        .min_w(px(layout::FILL_MIN)),
                    Side::Fixed => column
                        .w(px(layout::CONTROL_WIDTH))
                        .flex_shrink_0()
                        .min_w_0(),
                    Side::Fit => column.flex_none(),
                })
                .child(control)
                .when_some(beside_control, |column, (text, tone)| {
                    column.child(caption(text, tone, cx))
                }),
        )
        .into_any_element()
}

/// The closed control of a select. A click asks the owner for its list;
/// with `typeahead`, typing on it chooses (`Block::Select::typeahead`).
pub(super) fn select_control(
    options: &[Choice],
    disabled: bool,
    typeahead: bool,
    path: &str,
    page: &Page,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let chosen = options
        .iter()
        .find(|option| option.selected)
        .map(|option| option.label.clone())
        .unwrap_or_default();
    let Some(controls) = page.controls.clone() else {
        return surfaces::text(Variant::Body2, chosen).into_any_element();
    };
    // Where the control is, for its list to hang under.
    let anchor = window
        .use_keyed_state(page.id(&format!("{path}:anchor")), cx, |_, _| {
            AnchorBounds::default()
        })
        .read(cx)
        .clone();
    let open = controls.open_select.as_deref() == Some(path);
    let request = {
        let (anchor, path, options) = (anchor.clone(), path.to_string(), options.to_vec());
        move |focus: FocusHandle| {
            move |_: &gpui_kit::ClickEvent, window: &mut Window, cx: &mut App| {
                if let Some(bounds) = anchor.get() {
                    (controls.on_select)(
                        SelectRequest {
                            path: path.clone(),
                            anchor: bounds,
                            options: options.clone(),
                            focus: focus.clone(),
                        },
                        window,
                        cx,
                    );
                }
            }
        }
    };
    // The icon of the choice in effect, as its row in the list shows it.
    let icon = options
        .iter()
        .find(|option| option.selected)
        .and_then(|option| Some((option.icon?, choice_tint(option, cx))));
    let id = page.id(path);
    let select = Select::new(id.clone(), chosen)
        .open(open)
        .disabled(disabled)
        .when_some(icon, |select, (icon, tint)| select.icon(icon, tint))
        // Typing on the closed control chooses, as a click on a row of its
        // list does, where the block asks for it.
        .when(typeahead, |select| {
            let (on_action, choices) = (page.on_action.clone(), options.to_vec());
            select.typeahead(
                options.iter().map(|option| option.label.clone()),
                options.iter().position(|option| option.selected),
                move |place: usize, window: &mut Window, cx: &mut App| {
                    if let Some(choice) = choices.get(place) {
                        on_action(&choice.action, window, cx);
                    }
                },
            )
        });
    SelectFocusScope {
        id,
        disabled,
        build: Box::new(move |focus| {
            anchor
                .track(select.on_click(request(focus)), |_, _| {})
                .w_full()
                .into_any_element()
        }),
    }
    .into_any_element()
}

/// Draws a select and hands its owner the focus handle the select tracks, so
/// that the focus can go back to it when its list closes.
///
/// A select keeps that handle in keyed state under its id. GPUI keys such
/// state by the whole path of element ids, and draws a component such as the
/// select inside an id named after its type, so the handle is reached only
/// from inside a component, under that same name. Between this scope and the
/// select there is only the anchor's tracking `div`, which adds no id.
#[derive(IntoElement)]
struct SelectFocusScope {
    id: ElementId,
    disabled: bool,
    build: Box<dyn FnOnce(FocusHandle) -> AnyElement>,
}

impl RenderOnce for SelectFocusScope {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (id, disabled) = (self.id, self.disabled);
        let focus = window.with_id(ElementId::from(std::any::type_name::<Select>()), |window| {
            crate::mui::base::Base::new(&id, disabled, window, cx).handle(cx)
        });
        (self.build)(focus)
    }
}

/// The color of a choice's icon. A theme's icon is in a color of that theme,
/// as in the theme menu; any other takes the hue its kind has everywhere.
pub fn choice_tint(choice: &Choice, cx: &App) -> Option<Hsla> {
    if let Action::Theme(name) = &choice.action {
        return themes::entries(cx)
            .iter()
            .find(|entry| entry.name == *name)
            .map(|entry| themes::glyph_tint(entry.swatches[1], cx));
    }
    choice.icon.and_then(|icon| icons::tint(icon, cx))
}

/// A setting that is typed once and hidden: its input, or what is known of
/// the saved one with the means to replace or forget it.
pub(super) fn secret_control(
    id: FieldId,
    state: &SecretState,
    locked: &Option<String>,
    note: &Option<Note>,
    path: &str,
    page: &Page,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    // The control's height, so that the row does not jump between states.
    let line = || {
        h_flex()
            .min_h(px(text_field::HEIGHT))
            .gap(px(8.))
            .items_center()
    };
    if let Some(locked) = locked {
        return line()
            .child(surfaces::text(Variant::Body2, locked.clone()).text_color(muted))
            .into_any_element();
    }
    let press = |suffix: &str, label: &str, action: Action| {
        let on_action = page.on_action.clone();
        Button::new(page.id(&format!("{path}:{suffix}")))
            .label(label.to_string())
            .small()
            .on_click(move |_, window, cx| on_action(&action, window, cx))
    };
    if let Some(text) = state.text() {
        return v_flex()
            .child(
                line()
                    .child(
                        surfaces::text(Variant::Body2, text)
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(press("replace", "Replace", Action::ReplaceSecret(id)))
                    .child(
                        press("remove", "Remove", Action::RemoveSecret(id))
                            .text()
                            .error(),
                    ),
            )
            .when_some(under(&None, note), |column, (text, tone)| {
                column.child(caption(text, tone, cx))
            })
            .into_any_element();
    }
    let Some(input) = page.controls.as_ref().and_then(|c| c.fields.get(&id)) else {
        return div().into_any_element();
    };
    let field = TextField::new(page.id(path), input)
        .when_some(under(&None, note), |field, (text, tone)| {
            field.helper(text, tone)
        });
    h_flex()
        .items_start()
        .gap(px(8.))
        .child(div().flex_1().min_w_0().child(field))
        .when(*state == SecretState::Typing, |row| {
            row.child(
                h_flex()
                    .h(px(text_field::HEIGHT))
                    .items_center()
                    .child(press("keep", "Cancel", Action::KeepSecret(id)).text()),
            )
        })
        .into_any_element()
}
