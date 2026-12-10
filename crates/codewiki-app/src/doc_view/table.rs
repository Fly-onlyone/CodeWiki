//! The tables of a generated page, and the rows of a list.

use super::*;

/// The text style of a table, on whatever holds its rows.
pub(super) fn table_text(holder: Div) -> Div {
    let spec = Variant::Body2.spec();
    holder
        .text_size(px(spec.size))
        .line_height(px(spec.size * 1.43))
}

/// A cell of column `index`, taking that column's share of the width.
pub(super) fn table_cell(table: &Table, index: usize) -> Div {
    let total: f32 = table.columns.iter().map(|column| column.weight).sum();
    let column = &table.columns[index];
    div()
        .flex_basis(relative(column.weight / total.max(f32::EPSILON)))
        .flex_grow(1.)
        .flex_shrink(1.)
        .min_w_0()
        // A column of share cells keeps room for its bar and label: in a
        // narrow window its share of the width was less, the label was
        // drawn over the next column and the head wrapped ("Scor" / "e").
        .when(holds_shares(table, index), |cell| {
            cell.min_w(px(SHARE_BAR
                + SHARE_GAP
                + SHARE_LABEL
                + 2. * CELL_PADDING.0))
        })
        .px(px(CELL_PADDING.0))
        .py(px(CELL_PADDING.1))
        .when(column.numeric, |cell| cell.flex().justify_end())
}

/// Whether column `index` of the table holds share cells.
pub(super) fn holds_shares(table: &Table, index: usize) -> bool {
    table
        .rows
        .iter()
        .any(|row| matches!(row.get(index), Some(Cell::Share { .. })))
}

pub(super) fn table_head(table: &Table, cx: &App) -> Div {
    let theme = cx.theme();
    h_flex()
        .bg(theme.sidebar.opacity(HEAD_FILL))
        .border_b_1()
        .border_color(theme.muted_foreground.opacity(ROW_LINE))
        .font_weight(FontWeight::SEMIBOLD)
        .children(
            table
                .columns
                .iter()
                .enumerate()
                .map(|(index, column)| table_cell(table, index).child(column.label.clone())),
        )
}

pub(super) fn table_row(
    table: &Table,
    row_index: usize,
    path: &str,
    page: &Page,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = cx.theme();
    let (primary, rule) = (theme.primary, theme.muted_foreground.opacity(ROW_LINE));
    let last = row_index + 1 == table.rows.len();
    let id = page.id(&format!("{path}.{row_index}"));
    let hover = Hover::new(&id, window, cx);
    let policy = kit::Transition::new(scaled(duration::SHORTER)).ease(easing(curve::EASE_IN_OUT));
    let target = if hover.hovered { 1.0 } else { 0.0 };
    let lit = kit::transition((id.clone(), "lit"), target, policy, window, cx);
    let cells = table.rows[row_index]
        .iter()
        .enumerate()
        .map(|(index, content)| {
            let path = format!("{path}.{row_index}.{index}");
            table_cell(table, index).child(draw_cell(content, &path, page, cx))
        });
    let element = h_flex()
        .id(id)
        .relative()
        .items_center()
        .bg(primary.opacity(ROW_HOVER * lit))
        .when(!last, |row| row.border_b_1().border_color(rule))
        // A bar down the left edge of the row under the
        // pointer. It scales in there; here it fades in.
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .h_full()
                .w(px(3.))
                .bg(primary.opacity(lit)),
        )
        .children(cells);
    let element = hover.attach(element);
    // The rows a reader sees first.
    if row_index < STAGGER_CAP {
        element
            .enter(
                page.id(&format!("{path}.{row_index}:in")),
                Enter::row(row_index),
            )
            .into_any_element()
    } else {
        element.into_any_element()
    }
}

/// A whole table in one card: for a short table, or one inside a card.
pub(super) fn draw_table(
    table: &Table,
    path: &str,
    page: &Page,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let mut body = table_text(v_flex().relative()).child(table_head(table, cx));
    for row_index in 0..table.rows.len() {
        body = body.child(table_row(table, row_index, path, page, window, cx));
    }
    card(cx).child(body).into_any_element()
}

pub(super) fn draw_cell(cell: &Cell, path: &str, page: &Page, cx: &App) -> AnyElement {
    match cell {
        Cell::Line(spans) => line(spans, path, page, cx),
        // In a row of its own, so that the chip is as wide as its label and
        // not as wide as its column.
        Cell::Chip { label, tone } => h_flex()
            .child(feedback::chip(label.clone(), *tone, false, cx))
            .into_any_element(),
        Cell::Share { label, share, tone } => {
            let color = if *tone == Tone::Neutral {
                cx.theme().primary
            } else {
                tone.color(cx)
            };
            h_flex()
                .gap(px(SHARE_GAP))
                .items_center()
                .child(feedback::progress(*share, color, cx).w(px(SHARE_BAR)))
                .child(label.clone())
                .into_any_element()
        }
    }
}

pub(super) fn draw_row(row: &Row, id: ElementId, page: &Page) -> ListItemButton {
    let on_action = page.on_action.clone();
    let action = row.action.clone();
    let asides = row
        .asides
        .iter()
        .enumerate()
        .map(|(index, aside)| {
            // The button takes its press alone, so the row does not open.
            let on_action = page.on_action.clone();
            let action = aside.action.clone();
            IconButton::new((id.clone(), format!("aside-{index}")), aside.icon)
                .small()
                .toggled(aside.on)
                .tooltip(aside.tooltip.clone())
                .on_click(move |_, window, cx| on_action(&action, window, cx))
        })
        .collect::<Vec<_>>();
    ListItemButton::new(id, row.label.clone())
        .icon(row.icon)
        .code(row.code)
        .selected(row.selected)
        .highlighted(row.highlighted)
        .when_some(row.detail.clone(), |item, detail| item.secondary(detail))
        .when(!asides.is_empty(), |item| {
            item.trailing(h_flex().items_center().children(asides))
        })
        .on_click(move |_, window, cx| on_action(&action, window, cx))
}
