use super::*;
use crate::doc::{Cell, Column};

fn table(rows: usize) -> Block {
    let mut table = Table::new([Column::new("File")]);
    for row in 0..rows {
        table.row([Cell::text(row)]);
    }
    Block::Table(table)
}

#[test]
fn a_short_table_is_one_strip_and_a_long_one_is_a_strip_a_row() {
    let mut doc = Doc::new("Report");
    doc.heading("Short");
    doc.push(table(SPLIT_ROWS));
    doc.push(table(SPLIT_ROWS + 1));
    let strips = strips(&doc);
    assert_eq!(
        &strips[..4],
        [
            Strip::Title,
            Strip::Block(0),
            Strip::Block(1),
            Strip::TableHead(2)
        ]
    );
    assert_eq!(strips.len(), 4 + SPLIT_ROWS + 1);
    assert_eq!(strips[4], Strip::TableRow(2, 0));
    assert_eq!(strips.last(), Some(&Strip::TableRow(2, SPLIT_ROWS)));
}

#[test]
fn cards_stand_two_in_a_row_where_their_sentences_have_room() {
    // The least window, 960 wide, with the sidebar, and with the details too.
    let room = |pane: f32| pane - 2.0 * reading::gutter(pane, reading::WIDE_MEASURE) - 2.0;
    assert_eq!(columns(Some(room(960.0 - 280.0))), 2);
    assert_eq!(columns(Some(room(960.0 - 280.0 - 260.0))), 1);
    // The same window at 150 %, which has two thirds of the units.
    assert_eq!(columns(Some(room(640.0 - 280.0))), 1);
    assert_eq!(columns(None), 2);
}

/// A head word measured as 7 units a letter, a code character as 8.
fn floors_of(table: &Table) -> Vec<f32> {
    column_floors(table, |word| word.len() as f32 * 7.0, 8.0, None)
}

/// Padding on both sides, and the pixel to spare.
const ROOM: f32 = 2.0 * CELL_PADDING.0 + 1.0;

#[test]
fn a_column_keeps_room_for_the_longest_word_of_its_head() {
    // The Coverage page's table, where "Uncovered lines" ran over
    // "Covered" in a narrow window.
    let mut table = Table::new([
        Column::new("File").weight(2.0),
        Column::new("Covered"),
        Column::numeric("Uncovered lines").weight(0.8),
    ]);
    table.row([
        crate::doc::file("src/lib.rs").into(),
        Cell::Share {
            label: "40%".into(),
            share: 0.4,
            tone: Tone::Neutral,
        },
        Cell::text(3),
    ]);
    let floors = floors_of(&table);
    // Room for "Uncovered", the head's longest word: it wraps between
    // its words and never runs into the column before it.
    assert_eq!(floors[2], 9.0 * 7.0 + ROOM);
    // The share column keeps its bar and label, wider than its head.
    assert_eq!(floors[1], SHARE_BAR + SHARE_GAP + SHARE_LABEL + ROOM);
    // "lib.rs", the longest part of the path, beats the head "File".
    assert_eq!(floors[0], 6.0 * 8.0 + ROOM);
}

#[test]
fn a_path_breaks_only_after_a_slash() {
    // The Code health table, where narrow paths broke inside a name
    // ("src/ hook_brie fed.rs").
    let mut table = Table::new([
        Column::new("Score").weight(0.7),
        Column::new("File").weight(1.4),
        Column::new("Findings").weight(2.2),
    ]);
    for path in ["src/settings.rs", "src/hook_briefed.rs", "src/logs.rs"] {
        table.row([
            Cell::Share {
                label: "9".into(),
                share: 0.9,
                tone: Tone::Success,
            },
            crate::doc::file(path).into(),
            Cell::text("623 lines"),
        ]);
    }
    let floors = floors_of(&table);
    // "hook_briefed.rs" fits on a line of its own; "src/" may go above.
    assert_eq!(floors[1], 15.0 * 8.0 + ROOM);
    // The score column still makes room for its bar beside its label,
    // so the bars end before the paths and "Score" stays on one line.
    assert_eq!(floors[0], SHARE_BAR + SHARE_GAP + SHARE_LABEL + ROOM);
    // Text keeps room for its longest cell, "623 lines", which is wider
    // than the head "Findings": the column is not squeezed to a word.
    assert_eq!(floors[2], 9.0 * 7.0 + ROOM);
}

#[test]
fn a_command_in_a_code_span_keeps_its_whole_text_up_to_the_cap() {
    // The Tests page, where "Run with" had a floor of only "with" and the
    // command wrapped one word a line in a narrow window.
    let mut table = Table::new([
        Column::new("Test file").weight(2.0),
        Column::new("Run with").weight(1.4),
    ]);
    table.row([
        crate::doc::file("tests/math.rs").into(),
        crate::doc::code("cargo test -p tn").into(),
    ]);
    let floors = floors_of(&table);
    assert_eq!(floors[1], 16.0 * 8.0 + ROOM);
    // A longer command keeps the cap, and breaks between its words beyond.
    table.row([
        crate::doc::file("tests/more.rs").into(),
        crate::doc::code("cargo test -p tn-demo --test math").into(),
    ]);
    assert_eq!(floors_of(&table)[1], PATH_PART_CAP as f32 * 8.0 + ROOM);
}

#[test]
fn a_narrow_table_gives_way_down_to_what_never_breaks() {
    // The Tests page in a 992 px window with both side panes: the floors
    // gave way to the bare padding, the path broke inside its name
    // ("tests" / "/" / "math." / "rs") and the chip ran over "Tests".
    let mut table = Table::new([
        Column::new("Test file").weight(2.0),
        Column::new("Kind"),
        Column::numeric("Tests"),
        Column::new("Run with").weight(1.4),
    ]);
    table.row([
        crate::doc::file("tests/math.rs").into(),
        Cell::chip("integration", Tone::Neutral),
        Cell::text(2),
        crate::doc::code("cargo test -p tn-demo --test math").into(),
    ]);
    let fit = |room| column_floors(&table, |word| word.len() as f32 * 7.0, 8.0, Some(room));
    let narrow = fit(400.0);
    let total: f32 = narrow.iter().sum();
    assert!((total - 400.0).abs() < 0.01, "{narrow:?}");
    // "math.rs", the longest part of the path, stays on a line.
    assert!(narrow[0] >= 7.0 * 8.0 + ROOM, "{narrow:?}");
    // The chip keeps its label and its own padding and border.
    assert!(narrow[1] >= 11.0 * 7.0 + CHIP_ROOM + ROOM, "{narrow:?}");
    // The command breaks between its words, never inside "tn-demo".
    assert!(narrow[3] >= 7.0 * 8.0 + ROOM, "{narrow:?}");
    // With room to spare it keeps its whole text, up to the cap.
    assert_eq!(fit(2000.0)[3], PATH_PART_CAP as f32 * 8.0 + ROOM);
}

#[test]
fn a_chip_column_keeps_its_chip_whole_and_the_table_scrolls_when_it_cannot_fit() {
    // The Keyboard page: "Ctrl+Shift+Tab" was drawn over "Previous tab".
    let mut table = Table::new([
        Column::new("Keys").weight(0.6),
        Column::new("Action").weight(1.6),
    ]);
    table.row([
        Cell::chip("Ctrl+Shift+Tab", Tone::Neutral),
        Cell::text("Previous tab"),
    ]);
    let measure = |word: &str| word.len() as f32 * 7.0;
    // The chip's label, its padding and border, and the cell's own padding.
    let chip_column = 14.0 * 7.0 + CHIP_ROOM + ROOM;
    assert_eq!(floors_of(&table)[0], chip_column);
    // In a pane narrower than the floors together, the floors that never
    // break stay and the table scrolls sideways: the chip is not squeezed.
    let narrow = column_floors(&table, measure, 8.0, Some(150.0));
    assert!(narrow[0] >= chip_column, "{narrow:?}");
    assert!(scrolls_sideways(&narrow, Some(150.0)), "{narrow:?}");
    // With room for them it does not.
    let wide = column_floors(&table, measure, 8.0, Some(600.0));
    assert!(!scrolls_sideways(&wide, Some(600.0)), "{wide:?}");
}

#[test]
fn a_text_column_keeps_a_soft_floor_of_a_few_words() {
    let mut table = Table::new([
        Column::new("Name"),
        Column::new("Why"),
        Column::numeric("N"),
    ]);
    table.row([
        Cell::text("ab"),
        Cell::text("a long reason that wraps between its words"),
        Cell::text(123_456_789_012_345_u64),
    ]);
    let floors = floors_of(&table);
    // A short text asks only for itself, here less than its head "Name".
    assert_eq!(floors[0], 4.0 * 7.0 + ROOM);
    // A long text asks for the soft floor, not for its whole length.
    assert_eq!(floors[1], TEXT_FLOOR_CHARS as f32 * 7.0 + ROOM);
    // A column of numbers keeps no floor for its text.
    assert_eq!(floors[2], 7.0 + ROOM);
    // The soft floor gives way when the table has no room for it.
    let fit = column_floors(&table, |word| word.len() as f32 * 7.0, 8.0, Some(120.0));
    assert!(fit[1] < floors[1], "{fit:?}");
}

#[test]
fn a_very_long_part_of_a_path_does_not_widen_the_table_without_end() {
    let mut table = Table::new([Column::new("File")]);
    let long = format!("src/{}.rs", "a".repeat(60));
    table.row([crate::doc::file(&long).into()]);
    assert_eq!(floors_of(&table)[0], PATH_PART_CAP as f32 * 8.0 + ROOM);
}

#[test]
fn floors_that_never_break_are_kept_and_the_table_scrolls_sideways() {
    // The Hotspots table: six columns in a narrow window.
    let mut table = Table::new([
        Column::new("Score").weight(0.9),
        Column::new("File").weight(2.0),
        Column::numeric("Commits"),
        Column::numeric("Lines"),
        Column::new("Main author"),
        Column::numeric("Bus factor"),
    ]);
    table.row([
        Cell::Share {
            label: "42.0".into(),
            share: 0.42,
            tone: Tone::Neutral,
        },
        crate::doc::file("crates/codelore-app/src/settings_pages.rs").into(),
        Cell::text(12),
        Cell::text(900),
        Cell::text("someone"),
        Cell::text(1),
    ]);
    let fit = |room| column_floors(&table, |word| word.len() as f32 * 7.0, 8.0, Some(room));
    let wanted = floors_of(&table);
    // With room for them all, nothing changes, and the table fits.
    assert_eq!(fit(2000.0), wanted);
    assert!(!scrolls_sideways(&wanted, Some(2000.0)));
    // In 404, even the floors that keep every word and the file name's
    // parts whole are wider than the room. They are kept, the score keeps
    // its bar and label, and the table scrolls sideways: squeezed further,
    // the path broke inside its parts and the author's name inside itself.
    let narrow = fit(404.0);
    let total: f32 = narrow.iter().sum();
    assert!(total > 404.0, "{narrow:?}");
    assert!(scrolls_sideways(&narrow, Some(404.0)));
    assert_eq!(narrow[0], wanted[0]);
    assert!(
        narrow[1] >= "settings_pages.rs".len() as f32 * 8.0 + ROOM,
        "{narrow:?}"
    );
    for (index, (floor, want)) in narrow.iter().zip(&wanted).enumerate() {
        assert!(*floor <= *want, "{index}: {floor} > {want}");
    }
    // A table drawn with no known room never scrolls.
    assert!(!scrolls_sideways(&narrow, None));
}

#[test]
fn rows_are_known_by_what_they_do_not_by_their_place() {
    let row = |id: &str| Row::new(crate::icons::FOLDER, id, Action::OpenRepo(id.into()));
    let before = row_keys(&[row("row-demo"), row("cl-core"), row("other")]);
    // The first row is removed: the others keep their keys, and none
    // takes over the removed row's, nor the state GPUI keeps under it.
    let after = row_keys(&[row("cl-core"), row("other")]);
    assert_eq!(after, before[1..]);
    assert!(!after.contains(&before[0]));
    // Two rows that do the same are still told apart.
    let twins = row_keys(&[row("a"), row("a")]);
    assert_ne!(twins[0], twins[1]);
}

#[test]
fn an_empty_page_is_only_its_title() {
    assert_eq!(strips(&Doc::default()), [Strip::Title]);
}

#[test]
fn a_table_inside_a_card_stays_whole() {
    let mut doc = Doc::new("Settings");
    doc.push(Block::Card {
        title: "Keys".into(),
        chips: Vec::new(),
        body: vec![table(SPLIT_ROWS * 3)],
    });
    assert_eq!(strips(&doc), [Strip::Title, Strip::Block(0)]);
}

#[test]
fn a_live_update_keeps_the_place_the_page_still_has() {
    let at = |item_ix: usize, offset: f32| ListOffset {
        item_ix,
        offset_in_item: Pixels::from(offset),
    };
    // A row added or removed below: the reader stays where they were.
    assert_eq!(kept_top(at(5, 12.0), 30), at(5, 12.0));
    assert_eq!(kept_top(at(0, 0.0), 1), at(0, 0.0));
    // The page got shorter than where the reader was: its last strip.
    assert_eq!(kept_top(at(20, 12.0), 8), at(7, 0.0));
    assert_eq!(kept_top(at(8, 3.0), 8), at(7, 0.0));
    // A page is never empty, yet nothing goes below the first strip.
    assert_eq!(kept_top(at(3, 1.0), 0), at(0, 0.0));
}
