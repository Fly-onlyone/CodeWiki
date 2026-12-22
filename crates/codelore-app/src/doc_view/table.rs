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
/// all by the same share, down to what never breaks (see [`column_needs`]).
/// Those never give way: a table that needs more than its room keeps them
/// and scrolls sideways ([`scrolls_sideways`]), as MUI's `TableContainer`
/// does. Giving way further, down to the padding, broke the Tests page in a
/// narrow window: the path broke inside its name ("tests" / "/" / "math." /
/// "rs", "agent_proje" / "cts.rs"), the heads inside a word ("Ki" / "nd"),
/// and the chip "integration" ran over the column after it.
pub(super) fn column_floors(
    table: &Table,
    head_word: impl Fn(&str) -> f32,
    code_char: f32,
    room: Option<f32>,
) -> Vec<f32> {
    let (unbroken, wanted): (Vec<f32>, Vec<f32>) = (0..table.columns.len())
        .map(|index| column_needs(table, index, &head_word, code_char))
        .unzip();
    let Some(room) = room.filter(|room| wanted.iter().sum::<f32>() > *room) else {
        return wanted;
    };
    if unbroken.iter().sum::<f32>() <= room {
        give_way(&unbroken, &wanted, room)
    } else {
        unbroken
    }
}

/// Whether a table with these floors is wider than its `room`, and so is
/// drawn in a frame that scrolls sideways ([`sideways`]).
pub(super) fn scrolls_sideways(floors: &[f32], room: Option<f32>) -> bool {
    room.is_some_and(|room| floors.iter().sum::<f32>() > room + 0.5)
}

thread_local! {
    /// The sideways scroll of each wide table, by the serial of its page and
    /// the table's path. A long table is drawn a strip a row, each strip an
    /// element of its own, and they share one handle, so that the head and
    /// every row move together: GPUI keeps the offset in the handle, and
    /// each element that tracks it reads the same one. State keyed by an
    /// element id would give each strip its own.
    static SIDEWAYS: std::cell::RefCell<HashMap<(usize, String), ScrollHandle>> =
        std::cell::RefCell::new(HashMap::new());
}

/// The handle that scrolls the table at `path` of `page` sideways.
pub(super) fn sideways_scroll(page: &Page, path: &str) -> ScrollHandle {
    SIDEWAYS.with(|tables| {
        let mut tables = tables.borrow_mut();
        // Pages come and go; a few hundred handles of old ones are let go
        // at once, and a table shown again starts at its left edge.
        if tables.len() > 256 {
            tables.clear();
        }
        tables
            .entry((page.serial, path.to_string()))
            .or_insert_with(ScrollHandle::new)
            .clone()
    })
}

/// The room below the rows for the scrollbar of [`sideways`], in pixels.
const SIDEWAYS_BAR_ROOM: f32 = 12.0;

/// The scrollbar at the foot of what `scroll` moves sideways, over all of it.
/// It is always there when something goes on past the edge: Windows hides a
/// scrollbar until something scrolls, and a cut line or column then looked
/// complete.
pub(super) fn sideways_bar(scroll: &ScrollHandle) -> Div {
    div().absolute().inset_0().child(
        // At the foot of the layout, room below the rows included, and
        // not of the area that scrolls.
        Scrollbar::horizontal(scroll)
            .mode(ScrollbarMode::Always)
            .viewport_from_layout(),
    )
}

/// `content`, `width` wide, in a frame as wide as its card that scrolls it
/// sideways, with the scrollbar along its foot when `bar`. The wheel turned
/// up or down still scrolls the page: the frame takes only a sideways turn
/// (or Shift and the wheel), and does not turn the wheel into one.
pub(super) fn sideways(
    content: impl IntoElement,
    width: f32,
    scroll: &ScrollHandle,
    id: ElementId,
    bar: bool,
) -> AnyElement {
    let frame = div()
        .id(id.clone())
        .flex()
        .overflow_x_scroll()
        .restrict_scroll_to_axis()
        .track_scroll(scroll)
        .child(div().flex_none().w(px(width)).child(content));
    if bar {
        // An id of its own keeps the scrollbars of two tables apart, which one
        // line of code makes.
        div()
            .id(id)
            .relative()
            // Room of the bar's own, below the line under a long table's
            // head: over the head it stood right under the letters.
            .pb(px(SIDEWAYS_BAR_ROOM))
            .child(frame)
            .child(sideways_bar(scroll))
            .into_any_element()
    } else {
        frame.into_any_element()
    }
}

/// `high` brought down toward `low` until together they fit in `room`, each
/// column by the same share of what it asks above `low`, and never below it.
fn give_way(low: &[f32], high: &[f32], room: f32) -> Vec<f32> {
    let needed: f32 = low.iter().sum();
    let wanted: f32 = high.iter().sum();
    let give = ((room - needed).max(0.0) / (wanted - needed).max(f32::EPSILON)).min(1.0);
    low.iter()
        .zip(high)
        .map(|(low, high)| low + (high - low).max(0.0) * give)
        .collect()
}

/// The room for a chip beside its label: the padding and the border of
/// `feedback::chip` at its small size (`CHIP_SMALL` in gpui-mui).
pub(super) const CHIP_ROOM: f32 = 2.0 * 8.0 + 2.0;

/// What column `index` needs, its padding included, as two floors. The first
/// is room for what never breaks: the longest word of its head and of its
/// text, the longest part of a path, the longest word of a code span, a chip
/// (it does not wrap), and a share's bar and label. The second, the floor
/// when there is room for it, also keeps a code span such as a command whole
/// (up to [`PATH_PART_CAP`] characters) and a few words of text on a line
/// (up to [`TEXT_FLOOR_CHARS`]).
fn column_needs(
    table: &Table,
    index: usize,
    head_word: &impl Fn(&str) -> f32,
    code_char: f32,
) -> (f32, f32) {
    let column = &table.columns[index];
    let head = column
        .label
        .split_whitespace()
        .map(head_word)
        .fold(0.0, f32::max);
    let cells = || table.rows.iter().filter_map(move |row| row.get(index));
    let longest =
        |chars: fn(&Cell) -> usize, cap: usize| cells().map(chars).max().unwrap_or(0).min(cap);
    let code = |chars: usize| chars as f32 * code_char;
    // A digit stands for an average character of the text font.
    let text = |chars: usize| {
        if chars == 0 {
            0.0
        } else {
            head_word(&"0".repeat(chars))
        }
    };
    let path_part = code(longest(longest_path_part, PATH_PART_CAP));
    let code_word = code(longest(code_word_chars, PATH_PART_CAP));
    let code_whole = code(longest(code_span_chars, PATH_PART_CAP));
    // A column of numbers is narrow on purpose and keeps no room for its text.
    let (text_word, text_run) = if column.numeric {
        (0.0, 0.0)
    } else {
        (
            text(longest(text_word_chars, TEXT_FLOOR_CHARS)),
            text(longest(text_chars, TEXT_FLOOR_CHARS)),
        )
    };
    // The chip's label in the head's font, a little wider than its own.
    let chip = cells()
        .filter_map(|cell| match cell {
            Cell::Chip { label, .. } => Some(head_word(label) + CHIP_ROOM),
            _ => None,
        })
        .fold(0.0, f32::max);
    let share = if holds_shares(table, index) {
        SHARE_BAR + SHARE_GAP + SHARE_LABEL
    } else {
        0.0
    };
    let unbroken = head
        .max(path_part)
        .max(code_word)
        .max(text_word)
        .max(chip)
        .max(share);
    let wanted = unbroken.max(code_whole).max(text_run);
    // A pixel to spare: the text is shaped as a whole, and a sum of
    // advances can come out a hair short of it.
    let padded = |width: f32| width.ceil() + 1.0 + 2.0 * CELL_PADDING.0;
    (padded(unbroken), padded(wanted))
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

/// The most characters of one word of a plain code span in `cell`: a
/// command breaks between its words, never inside one.
fn code_word_chars(cell: &Cell) -> usize {
    let Cell::Line(spans) = cell else {
        return 0;
    };
    spans
        .iter()
        .filter_map(|span| match span {
            Span::Code(text) => text
                .split_whitespace()
                .map(|word| word.chars().count())
                .max(),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

/// The most characters of one word of `cell` set in the text font.
fn text_word_chars(cell: &Cell) -> usize {
    let Cell::Line(spans) = cell else {
        return 0;
    };
    spans
        .iter()
        .filter_map(|span| match span {
            Span::Text(text) | Span::Strong(text) => Some(text.as_str()),
            Span::Link {
                label, code: false, ..
            } => Some(label.as_str()),
            _ => None,
        })
        .flat_map(str::split_whitespace)
        .map(|word| word.chars().count())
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
    if scrolls_sideways(&floors, page.room) {
        let scroll = sideways_scroll(page, path);
        let width = floors.iter().sum();
        let id = page.id(&format!("{path}:sideways"));
        return card(cx)
            .child(sideways(body, width, &scroll, id, true))
            .into_any_element();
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
