//! What a page leads on with, as `doc_view` draws it: cards beside each
//! other, steps joined by a line, and chips (`docs/looks/wiki-by-feature`).

use gpui_kit::{ClickEvent, Role};

use super::*;
use crate::doc::{Chip, Step, Tile};
use crate::glass;
use crate::icons::Tinted;
use crate::mui::base::{Base, Ink, OnClick, focus_ring};
use crate::mui::interaction;

/// Between two cards, both ways.
const TILE_GAP: f32 = 10.0;
/// The narrowest page that shows two cards beside each other: less, and a
/// sentence would take a line for every two or three words.
const TWO_COLUMNS: f32 = 520.0;
const TILE_PADDING: (f32, f32) = (14.0, 10.0);
const TILE_ICON: f32 = 20.0;
const TILE_ICON_GAP: f32 = 12.0;
/// The line of a card's sentence, which is set closer than a caption.
const TILE_LINE: f32 = 17.0;

/// The numbered circle of a step, and the line down to the next.
const STEP_DOT: f32 = 28.0;
const STEP_BORDER: f32 = 2.0;
const STEP_GAP: f32 = 14.0;
/// `Chip.js`, `filled`: the color at 15% behind the label.
const STEP_FILL: f32 = 0.15;

const CHIP_GAP: f32 = 8.0;
const CHIP_HEIGHT: f32 = 34.0;
const CHIP_PADDING: f32 = 14.0;
const CHIP_ICON: f32 = 18.0;

/// How many cards stand beside each other on a page with `room`.
pub(super) fn columns(room: Option<f32>) -> usize {
    match room {
        Some(room) if room < TWO_COLUMNS => 1,
        _ => 2,
    }
}

/// What a press does: the page's owner carries the action out.
fn press(page: &Page, action: &Action) -> OnClick {
    let (on_action, action) = (page.on_action.clone(), action.clone());
    Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| on_action(&action, window, cx))
}

fn icon(icon: Tinted, size: f32, cx: &App) -> Div {
    let tint = icon.tint(cx).unwrap_or(cx.theme().muted_foreground);
    div()
        .flex_none()
        .child(Icon::new(icon.icon).with_size(px(size)).text_color(tint))
}

pub(super) fn draw_tiles(tiles: &[Tile], path: &str, page: &Page) -> AnyElement {
    let columns = columns(page.room);
    let rows = tiles.chunks(columns).enumerate().map(|(row, tiles)| {
        // The cards of a row are as high as its highest.
        h_flex()
            .items_stretch()
            .gap(px(TILE_GAP))
            .children(tiles.iter().enumerate().map(|(column, tile)| TileCard {
                id: page.id(&format!("{path}.{}", row * columns + column)),
                on_click: press(page, &tile.action),
                tile: tile.clone(),
            }))
            // A last card without a neighbour keeps its width.
            .children((tiles.len()..columns).map(|_| div().flex_1()))
    });
    v_flex().gap(px(TILE_GAP)).children(rows).into_any_element()
}

#[derive(IntoElement)]
struct TileCard {
    id: ElementId,
    tile: Tile,
    on_click: OnClick,
}

impl RenderOnce for TileCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = Base::new(&self.id, false, window, cx);
        let (fill, border) = surface(&self.id, &base, window, cx);
        let theme = cx.theme();
        let (primary, muted) = (theme.primary, theme.muted_foreground);
        let ink = Ink {
            radius: theme.radius_lg / px(1.),
            centered: false,
            color: primary,
        };
        let Tile {
            title, text, count, ..
        } = self.tile;
        // Flat, as a stat tile is: the shadow would lie over the neighbour.
        let element = card(cx)
            .shadow_none()
            .id(self.id)
            .role(Role::Button)
            .aria_label(format!("{title}. {text}"))
            .flex_1()
            .min_w_0()
            .bg(fill)
            .border_color(border)
            .when(base.focused, |tile| tile.shadow(vec![focus_ring(primary)]))
            .child(
                h_flex()
                    .relative()
                    .items_start()
                    .px(px(TILE_PADDING.0))
                    .py(px(TILE_PADDING.1))
                    .gap(px(TILE_ICON_GAP))
                    .child(icon(self.tile.icon, TILE_ICON, cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(surfaces::text(Variant::H6, title))
                            .child(
                                surfaces::text(Variant::Caption, text)
                                    .line_height(px(TILE_LINE))
                                    .text_color(muted),
                            )
                            .children(count.map(|count| {
                                surfaces::text(Variant::Caption, count)
                                    .mt(px(4.))
                                    .line_height(px(TILE_LINE))
                                    .text_color(muted)
                            })),
                    ),
            );
        base.attach(element, ink, false, Some(self.on_click), cx)
    }
}

/// The fill and the border of a card that can be pressed: under the pointer
/// it is washed as a row of a list is, and its border takes the main color.
fn surface(id: &ElementId, base: &Base, window: &mut Window, cx: &mut App) -> (Hsla, Hsla) {
    let look = interaction::current(cx);
    let primary = cx.theme().primary;
    let (wash, border) = if base.hovered {
        (look.row_hover, primary)
    } else {
        (0.0, glass::tinted_border(cx))
    };
    let policy = kit::Transition::new(scaled(duration::SHORTER)).ease(easing(curve::EASE_IN_OUT));
    let wash = kit::transition(
        (id.clone(), "wash"),
        primary.opacity(wash),
        policy.clone(),
        window,
        cx,
    );
    let border = kit::transition((id.clone(), "border"), border, policy, window, cx);
    let wash = interaction::pressed(wash, look.row_pressed, base.press);
    (surfaces::card_fill(cx).blend(wash), border)
}

pub(super) fn draw_steps(steps: &[Step], path: &str, page: &Page, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let (primary, rule, muted) = (theme.primary, theme.border, theme.muted_foreground);
    let last = steps.len().saturating_sub(1);
    let rows = steps.iter().enumerate().map(|(index, step)| {
        let dot = h_flex()
            .flex_none()
            .size(px(STEP_DOT))
            .justify_center()
            .rounded_full()
            .border(px(STEP_BORDER))
            .border_color(primary)
            .bg(primary.opacity(STEP_FILL))
            .child(surfaces::text(Variant::H6, (index + 1).to_string()));
        let rail = v_flex()
            .flex_none()
            .w(px(STEP_DOT))
            .items_center()
            .child(dot)
            .when(index < last, |rail| {
                rail.child(div().flex_1().w(px(STEP_BORDER)).my(px(4.)).bg(rule))
            });
        // The first line stands on the middle of the circle.
        let words = v_flex()
            .flex_1()
            .min_w_0()
            .pt(px(3.))
            .when(index < last, |words| words.pb(px(18.)))
            .child(surfaces::text(Variant::Body2, step.does.clone()))
            .when(!step.under.is_empty(), |words| {
                let under = line(&step.under, &format!("{path}.{index}"), page, cx);
                words.child(div().text_color(muted).child(under))
            });
        h_flex()
            .items_stretch()
            .gap(px(STEP_GAP))
            .child(rail)
            .child(words)
    });
    v_flex().children(rows).into_any_element()
}

pub(super) fn draw_chips(chips: &[Chip], path: &str, page: &Page) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap(px(CHIP_GAP))
        .children(chips.iter().enumerate().map(|(index, chip)| ChipButton {
            id: page.id(&format!("{path}.{index}")),
            on_click: chip.action.as_ref().map(|action| press(page, action)),
            chip: chip.clone(),
        }))
        .into_any_element()
}

/// A chip. Its label wraps in a page too narrow for it rather than being cut.
#[derive(IntoElement)]
struct ChipButton {
    id: ElementId,
    chip: Chip,
    on_click: Option<OnClick>,
}

impl RenderOnce for ChipButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let disabled = self.on_click.is_none();
        let base = Base::new(&self.id, disabled, window, cx);
        let (fill, border) = surface(&self.id, &base, window, cx);
        let look = interaction::current(cx);
        let theme = cx.theme();
        let primary = theme.primary;
        let label = surfaces::text(Variant::Body2, self.chip.label.clone()).min_w_0();
        let chip = h_flex()
            .id(self.id)
            .relative()
            .min_w_0()
            .max_w_full()
            .when(!disabled, |chip| {
                chip.role(Role::Button).aria_label(self.chip.label.clone())
            })
            .when(base.focused, |chip| chip.shadow(vec![focus_ring(primary)]));
        let (element, radius) = if self.chip.code {
            // As inline code in a note.
            let wash = if base.hovered { look.hover } else { 0.0 };
            let radius = theme.radius / px(1.) / 2.0;
            let chip = chip
                .px(px(6.))
                .rounded(px(radius))
                .bg(theme.link.opacity(reading::INLINE_CODE_FILL + wash))
                .text_color(Hue::Cyan.color(theme))
                .child(label.font_family(theme.mono_font_family.clone()));
            (chip, radius)
        } else {
            let radius = CHIP_HEIGHT / 2.0;
            let chip = chip
                .min_h(px(CHIP_HEIGHT))
                .px(px(CHIP_PADDING))
                .gap(px(8.))
                .rounded(px(radius))
                .border_1()
                .border_color(border)
                .bg(fill)
                .children(self.chip.icon.map(|of_it| icon(of_it, CHIP_ICON, cx)))
                .child(label);
            (chip, radius)
        };
        let ink = Ink {
            radius,
            centered: false,
            color: primary,
        };
        base.attach(element, ink, disabled, self.on_click, cx)
    }
}
