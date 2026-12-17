//! The tables of a generated page, and the rows of a list.

use super::*;

/// The text style of a table, on whatever holds its rows.
pub(super) fn table_text(holder: Div) -> Div {
    let spec = Variant::Body2.spec();
    holder
        .text_size(px(spec.size))
        .line_height(px(spec.size * 1.43))
}

/// The most characters of a path a column makes room for on one line. A
/// longer part of a path still breaks inside, rather than the table getting
/// wider than the page.
pub(super) const PATH_PART_CAP: usize = 24;

/// The most characters of running text a column makes room for on one line.
/// Without it a column of words had a floor of only its head's longest word,
/// and a narrow window squeezed it to one word a line. A column whose text is
/// all shorter asks only for its longest cell.
pub(super) const TEXT_FLOOR_CHARS: usize = 14;

/// A cell of column `index`, taking that column's share of the width and
/// never less than its floor (see [`column_floors`]).
pub(super) fn table_cell(table: &Table, floors: &[f32], index: usize) -> Div {
    let total: f32 = table.columns.iter().map(|column| column.weight).sum();
    let column = &table.columns[index];
    div()
        .flex_basis(relative(column.weight / total.max(f32::EPSILON)))
        .flex_grow(1.)
        .flex_shrink(1.)
        .min_w(px(floors
            .get(index)
            .copied()
            .unwrap_or(2. * CELL_PADDING.0)))
        .px(px(CELL_PADDING.0))
        .py(px(CELL_PADDING.1))
}

/// The narrowest each column of `table` gets, its padding included, in
/// design units: room for the longest word of its head, for the longest part
/// of a path or the whole of a code span in it (up to [`PATH_PART_CAP`]
/// characters), for a few words of its text (up to [`TEXT_FLOOR_CHARS`]),
/// and for a share's bar and label. A column narrower than
/// its head's longest word had that word drawn over the column before it
/// ("CoveredUncovered lines"); a path in a column narrower than its longest
/// part broke inside a name ("src/ hook_brie fed.rs"), where a path is to
/// break only after a `/`; and a share column narrower than its bar had the
/// label drawn over the next column and the head wrapped ("Scor" / "e").
///
/// `head_word` measures a word in the head's font; `code_char` is the width
/// of one character in the code font a path is set in. `room` is how wide
/// the table can be, when known: floors that together ask for more give way,
/// all by the same share, down to a share column's bar and label and every
/// other column's padding. The table then stays inside its card, and a head
/// that has to break inside a word breaks inside its own column.
pub(super) fn column_floors(
    table: &Table,
    head_word: impl Fn(&str) -> f32,
    code_char: f32,
    room: Option<f32>,
) -> Vec<f32> {
    let padding = 2.0 * CELL_PADDING.0;
    let share_floor = SHARE_BAR + SHARE_GAP + SHARE_LABEL + 1.0 + padding;
    let hard: Vec<f32> = (0..table.columns.len())
        .map(|index| {
            if holds_shares(table, index) {
                share_floor
            } else {
                padding
            }
        })
        .collect();
    let soft = wanted_floors(table, head_word, code_char);
    let wanted: f32 = soft.iter().sum();
    let Some(room) = room.filter(|room| wanted > *room) else {
        return soft;
    };
    let needed: f32 = hard.iter().sum();
    let spare = (room - needed).max(0.0);
    let give = spare / (wanted - needed).max(f32::EPSILON);
    soft.iter()
        .zip(&hard)
        .map(|(soft, hard)| hard + (soft - hard).max(0.0) * give.min(1.0))
        .collect()
}

/// The floors of [`column_floors`] when there is room for them all.
fn wanted_floors(table: &Table, head_word: impl Fn(&str) -> f32, code_char: f32) -> Vec<f32> {
    (0..table.columns.len())
        .map(|index| {
            let head = table.columns[index]
                .label
                .split_whitespace()
                .map(&head_word)
                .fold(0.0, f32::max);
            let cells = || table.rows.iter().filter_map(move |row| row.get(index));
            // A path keeps its longest part on a line, and a plain code span
            // such as a command keeps its whole text, both up to the cap.
            let path = cells()
                .map(|cell| longest_path_part(cell).max(code_span_chars(cell)))
                .max()
                .unwrap_or(0)
                .min(PATH_PART_CAP) as f32
                * code_char;
            // A column of words keeps room for a few of them on a line. A
            // column of numbers is narrow on purpose and keeps none.
            let words = if table.columns[index].numeric {
                0
            } else {
                cells()
                    .map(text_chars)
                    .max()
                    .unwrap_or(0)
                    .min(TEXT_FLOOR_CHARS)
            };
            let text = if words == 0 {
                0.0
            } else {
                // A digit stands for an average character of the text font.
                head_word(&"0".repeat(words))
            };
            let share = if holds_shares(table, index) {
                SHARE_BAR + SHARE_GAP + SHARE_LABEL
            } else {
                0.0
            };
            // A pixel to spare: the text is shaped as a whole, and a sum of
            // advances can come out a hair short of it.
            head.max(path).max(text).max(share).ceil() + 1.0 + 2.0 * CELL_PADDING.0
        })
        .collect()
}

/// The most characters a path in `cell` holds between two places it may
/// break, which is after a `/`: a path is a link in the code font.
fn longest_path_part(cell: &Cell) -> usize {
    let Cell::Line(spans) = cell else {
        return 0;
    };
    spans
        .iter()
        .filter_map(|span| match span {
            Span::Link {
                label, code: true, ..
            } => Some(label),
            _ => None,
        })
        .flat_map(|label| label.split_inclusive('/'))
        .map(|part| part.chars().count())
        .max()
        .unwrap_or(0)
}

/// The most characters of a plain code span in `cell`, such as the command
/// on the Tests page. Without it "cargo test -p tn-demo --test math" had a
/// floor of only its head's word "with" and wrapped one word a line.
fn code_span_chars(cell: &Cell) -> usize {
    let Cell::Line(spans) = cell else {
        return 0;
    };
    spans
        .iter()
        .filter_map(|span| match span {
            Span::Code(text) => Some(text.chars().count()),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// How many characters of `cell` are set in the text font: its plain and
/// strong text and its links that are not code.
fn text_chars(cell: &Cell) -> usize {
    let Cell::Line(spans) = cell else {
        return 0;
    };
    spans
        .iter()
        .map(|span| match span {
            Span::Text(text) | Span::Strong(text) => text.chars().count(),
            Span::Link {
                label, code: false, ..
            } => label.chars().count(),
            _ => 0,
        })
        .sum()
}

/// [`column_floors`], measured in the fonts the table is drawn in.
pub(super) fn measured_floors(table: &Table, room: Option<f32>, cx: &App) -> Vec<f32> {
    thread_local! {
        /// Words measured before, by font family, weight, zoom and text: a
        /// long table measures its head again for each row in view, on
        /// every frame of a hover.
        static MEASURED: std::cell::RefCell<HashMap<(SharedString, u16, u32, String), f32>> =
            std::cell::RefCell::new(HashMap::new());
    }
    let theme = cx.theme();
    let system = cx.text_system();
    let size = px(Variant::Body2.spec().size);
    let width = |font: &Font, text: &str| -> f32 {
        let key = (
            font.family.clone(),
            font.weight.0 as u16,
            zoom::factor().to_bits(),
            text.to_string(),
        );
        if let Some(width) = MEASURED.with(|measured| measured.borrow().get(&key).copied()) {
            return width;
        }
        let id = system.resolve_font(font);
        let width = text
            .chars()
            .map(|ch| {
                system
                    .advance(id, size, ch)
                    .map_or(0.0, |advance| advance.width / px(1.))
            })
            .sum();
        MEASURED.with(|measured| measured.borrow_mut().insert(key, width));
        width
    };
    let mut head = font(theme.font_family.clone());
    head.weight = FontWeight::SEMIBOLD;
    let code = font(theme.mono_font_family.clone());
    // The code font is monospaced: every character is as wide as a digit.
    let code_char = width(&code, "0");
    column_floors(table, |word| width(&head, word), code_char, room)
}

/// Whether column `index` of the table holds share cells.
pub(super) fn holds_shares(table: &Table, index: usize) -> bool {
    table
        .rows
        .iter()
        .any(|row| matches!(row.get(index), Some(Cell::Share { .. })))
}

pub(super) fn table_head(table: &Table, floors: &[f32], cx: &App) -> Div {
    let theme = cx.theme();
    h_flex()
        .bg(theme.sidebar.opacity(HEAD_FILL))
        .border_b_1()
        .border_color(theme.muted_foreground.opacity(ROW_LINE))
        .font_weight(FontWeight::SEMIBOLD)
        .children(table.columns.iter().enumerate().map(|(index, column)| {
            // Set to the right as text, not as a flex item: a flex item is
            // as wide as its text unwrapped, and a head wider than its
            // column ran left over the column before it. As text it wraps
            // between its words, which the column's floor makes room for.
            table_cell(table, floors, index)
                .when(column.numeric, |cell| cell.text_right())
                .child(column.label.clone())
        }))
}

pub(super) fn table_row(
    table: &Table,
    floors: &[f32],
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
            table_cell(table, floors, index)
                .when(table.columns[index].numeric, |cell| {
                    cell.flex().justify_end()
                })
                .child(draw_cell(content, &path, page, cx))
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
    let floors = measured_floors(table, page.room, cx);
    let mut body = table_text(v_flex().relative()).child(table_head(table, &floors, cx));
    for row_index in 0..table.rows.len() {
        body = body.child(table_row(table, &floors, row_index, path, page, window, cx));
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

/// What each row of a list is known by, in its element ids: what the row
/// does, with a count for a second row that does the same. GPUI keeps an
/// element's state, a tooltip shown included, under its id, and lets go of
/// a tooltip only when the pointer moves. With rows known by their place, a
/// row whose remove icon was clicked handed its place to the row below it,
/// and that row took over the shown "Remove from list", which stayed where
/// the removed icon had been. Known by what they do, rows keep their own
/// state as rows above them come and go, and a removed row's goes with it.
pub(super) fn row_keys(rows: &[Row]) -> Vec<String> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    rows.iter()
        .map(|row| {
            let action = format!("{:?}", row.action);
            let count = seen.entry(action.clone()).or_default();
            let key = match *count {
                0 => action,
                n => format!("{action}#{n}"),
            };
            *count += 1;
            key
        })
        .collect()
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
