//! What the search field suggests while it is typed in: the hits of its text,
//! looked up at each pause in typing, in a list under the field.
//!
//! The field keeps the keys. Down moves from the field into the list and on
//! down it; Up moves back up and, from the first row, back to the field.
//! Enter opens the highlighted hit, or, with none highlighted, the Search
//! page of every hit, as before the list existed.

use std::cell::RefCell;
use std::time::Duration;

use gpui_kit::Task;
use serde_json::Value;

use crate::live::{self, HitTarget};
use crate::mui::list;
use crate::mui::menu::AnchorBounds;

/// How long typing must pause before the field's text is looked up.
pub const PAUSE: Duration = Duration::from_millis(150);
/// How many hits the list shows.
pub const LIMIT: usize = 10;

// The list is `gpui-mui`'s `Listbox`, which holds its rows to 40% of the
// window and scrolls them. A row cut by that edge shows as a sliver under the
// last whole one, and a heading can end the visible list. So the app gives it
// only the rows that fit whole, by the measures the crate draws them at, in
// design units.
/// `autocomplete.rs`, `HEIGHT_SHARE`: the list's most height, of the window's.
const HEIGHT_SHARE: f32 = 0.4;
/// `autocomplete.rs`, `LIST_PADDING`: the space above and below the rows.
const LIST_PADDING: f32 = 8.0;
/// `list.rs`, `SUBHEADER_HEIGHT`: a group's heading.
const SUBHEADER_HEIGHT: f32 = 48.0;
/// `list.rs`, `TWO_LINE_HEIGHT`: a row with a quieter line under its label.
const TWO_LINE_HEIGHT: f32 = 52.0;

/// How many rows the group of the best hit gets before the others share.
const LEAD_ROWS: usize = 3;

fn row_height(hit: &HitTarget) -> f32 {
    if hit.detail.is_empty() {
        list::ROW_HEIGHT
    } else {
        TWO_LINE_HEIGHT
    }
}

/// How many hits of each of `groups` the list shows when the window is
/// `window_height` high: only whole rows, and a group's heading only with its
/// first row.
///
/// The group `lead`, which holds the best hit, gets up to [`LEAD_ROWS`] rows
/// first, as long as one row of another group still fits after them: with one
/// row for each group a question showed a single note, and the right one was
/// the second. The rest is dealt out in turns, as the search deals its
/// places, so that a long group of notes does not push the symbols out of the
/// list. Always at least the first row of the first group that has one, even
/// in a window too low for it.
pub fn fit(
    groups: &[(&'static str, Vec<HitTarget>)],
    lead: usize,
    window_height: f32,
) -> Vec<usize> {
    let budget = window_height * HEIGHT_SHARE;
    let mut used = 2.0 * LIST_PADDING;
    let mut shown = vec![0; groups.len()];
    let other = groups
        .iter()
        .enumerate()
        .filter(|(group, _)| *group != lead)
        .find_map(|(_, (_, hits))| hits.first())
        .map_or(0.0, |hit| SUBHEADER_HEIGHT + row_height(hit));
    if let Some((_, hits)) = groups.get(lead) {
        let mut top = SUBHEADER_HEIGHT;
        for hit in hits.iter().take(LEAD_ROWS) {
            if used + top + row_height(hit) + other > budget {
                break;
            }
            used += top + row_height(hit);
            top = 0.0;
            shown[lead] += 1;
        }
    }
    let mut round = 0;
    let mut progress = true;
    while progress {
        progress = false;
        for (group, (_, hits)) in groups.iter().enumerate() {
            let Some(hit) = hits.get(shown[group]) else {
                continue;
            };
            // The group ahead waits until the others have as many rows.
            if shown[group] > round {
                progress = true;
                continue;
            }
            let row = row_height(hit);
            let heading = if shown[group] == 0 {
                SUBHEADER_HEIGHT
            } else {
                0.0
            };
            if used + heading + row <= budget {
                used += heading + row;
                shown[group] += 1;
                progress = true;
            }
        }
        round += 1;
    }
    if shown.iter().all(|count| *count == 0)
        && let Some(first) = groups.iter().position(|(_, hits)| !hits.is_empty())
    {
        shown[first] = 1;
    }
    shown
}

#[derive(Default)]
pub struct Suggestions {
    /// The text the hits are for, trimmed.
    query: String,
    groups: Vec<(&'static str, Vec<HitTarget>)>,
    open: bool,
    /// The row the keys act on; `None` while they act on the field.
    highlighted: Option<usize>,
    /// The lookup that waits for typing to pause, or runs. Dropping it
    /// cancels it, so a new one replaces it at each change of the text.
    pub task: Option<Task<()>>,
    /// Where the field is drawn, for the list to hang under.
    pub anchor: AnchorBounds,
    /// The group of the best hit, whose rows the list shows first of all.
    lead: usize,
    /// How many rows of each group the list showed in its last frame, when it
    /// left some out: the keys do not move onto a row nobody sees, and a row
    /// stands for the hit it shows, not for one that was left out before it.
    shown: RefCell<Option<Vec<usize>>>,
    /// Whether the field has the focus, as far as its events and typing
    /// tell. Hits that come while it has not are kept, with the list closed:
    /// a list that opened after the focus left stayed over the page.
    focused: bool,
}

impl Suggestions {
    /// Show the hits of `query`, with no row highlighted. While the field
    /// has not the focus they are only kept, for [`Suggestions::reopen`].
    pub fn show(&mut self, query: &str, hits: &Value) {
        self.query = query.trim().to_string();
        self.groups = live::hit_groups(hits);
        self.lead = live::best_group(hits, &self.groups);
        self.open = self.focused;
        self.highlighted = None;
    }

    /// Show `groups`, found for `query` in the app itself, with no row
    /// highlighted: the sidebar's filter of the notes.
    pub fn show_targets(&mut self, query: &str, groups: Vec<(&'static str, Vec<HitTarget>)>) {
        self.query = query.trim().to_string();
        self.groups = groups;
        self.lead = 0;
        self.open = true;
        self.highlighted = None;
    }

    /// Hide the list, keeping its hits for when the field has the focus
    /// again, and drop a lookup that has not answered.
    pub fn close(&mut self) {
        self.open = false;
        self.highlighted = None;
        self.task = None;
    }

    /// The field lost the focus: hide the list and drop a lookup that has
    /// not answered, so that its answer opens nothing.
    pub fn blur(&mut self) {
        self.focused = false;
        self.close();
    }

    /// Whether a lookup waits for typing to pause, or runs.
    pub fn waiting(&self) -> bool {
        self.task.is_some()
    }

    /// Forget the hits: the field is empty.
    pub fn clear(&mut self) {
        self.close();
        self.query.clear();
        self.groups.clear();
    }

    /// The text changed: the keys act on the field again until new hits
    /// come. The old ones stay in view meanwhile. Only a field with the
    /// focus is typed in.
    pub fn typed(&mut self) {
        self.focused = true;
        self.highlighted = None;
    }

    /// The field has the focus: show the list again if its hits are those
    /// of `text`. Whether it is open now.
    pub fn reopen(&mut self, text: &str) -> bool {
        self.focused = true;
        if !self.query.is_empty() && self.query == text.trim() {
            self.open = true;
        }
        self.open
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn groups(&self) -> &[(&'static str, Vec<HitTarget>)] {
        &self.groups
    }

    /// Which of the groups holds the best hit.
    pub fn lead(&self) -> usize {
        self.lead
    }

    pub fn highlighted(&self) -> Option<usize> {
        self.highlighted
    }

    /// Highlight the row `row`, or none; a row past the last is none.
    pub fn set_highlighted(&mut self, row: Option<usize>) {
        self.highlighted = row.filter(|row| *row < self.count());
    }

    /// The hits whose rows the list shows, in the order of the rows.
    fn rows(&self) -> impl Iterator<Item = &HitTarget> {
        let shown = self.shown.borrow().clone();
        self.groups
            .iter()
            .enumerate()
            .flat_map(move |(group, (_, targets))| {
                let rows = shown.as_ref().map_or(targets.len(), |shown| {
                    shown.get(group).copied().unwrap_or(0)
                });
                targets.iter().take(rows)
            })
    }

    /// The rows the keys can reach: those the list shows.
    fn count(&self) -> usize {
        self.rows().count()
    }

    /// The list drew `shown` rows of each group, or all of them with `None`.
    pub fn set_shown(&self, shown: Option<Vec<usize>>) {
        self.shown.replace(shown);
    }

    /// The hit whose row is at `index`, counted across the groups.
    pub fn target(&self, index: usize) -> Option<&HitTarget> {
        self.rows().nth(index)
    }

    /// The highlighted hit, which Enter opens.
    pub fn chosen(&self) -> Option<&HitTarget> {
        self.target(self.highlighted?)
    }

    /// Down: into the list from the field, then on down it, stopping at the
    /// last row.
    pub fn down(&mut self) {
        let count = self.count();
        if count == 0 {
            return;
        }
        self.highlighted = Some(match self.highlighted {
            None => 0,
            Some(row) => (row + 1).min(count - 1),
        });
    }

    /// Up: back up the list, and from its first row back to the field.
    pub fn up(&mut self) {
        self.highlighted = match self.highlighted {
            None | Some(0) => None,
            Some(row) => Some(row - 1),
        };
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::doc::Action;

    fn shown() -> Suggestions {
        let mut suggestions = Suggestions::default();
        suggestions.typed();
        suggestions.show(
            " okx ",
            &json!([
                {"kind": "symbol", "key": "app::OKXClient"},
                {"kind": "note", "key": "a/OKX REST Client.md", "title": "OKX REST Client"},
                {"kind": "file", "key": "src/okx.py"}
            ]),
        );
        suggestions
    }

    #[test]
    fn rows_are_counted_across_the_groups_in_their_order() {
        let suggestions = shown();
        let headings: Vec<&str> = suggestions.groups().iter().map(|(h, _)| *h).collect();
        assert_eq!(headings, ["Notes", "Symbols", "Files"]);
        let actions: Vec<Action> = (0..3)
            .map(|row| suggestions.target(row).unwrap().action.clone())
            .collect();
        assert_eq!(
            actions,
            [
                Action::Note("a/OKX REST Client.md".into()),
                Action::Symbol("app::OKXClient".into()),
                Action::File("src/okx.py".into())
            ]
        );
        assert!(suggestions.target(3).is_none());
    }

    #[test]
    fn the_keys_move_from_the_field_into_the_list_and_back() {
        let mut suggestions = shown();
        assert!(suggestions.is_open());
        assert_eq!(
            suggestions.chosen(),
            None,
            "Enter searches the field's text"
        );
        suggestions.down();
        assert_eq!(suggestions.highlighted(), Some(0));
        suggestions.down();
        suggestions.down();
        suggestions.down();
        assert_eq!(
            suggestions.highlighted(),
            Some(2),
            "Down stops at the last row"
        );
        assert_eq!(
            suggestions.chosen().map(|t| t.action.clone()),
            Some(Action::File("src/okx.py".into()))
        );
        suggestions.up();
        suggestions.up();
        assert_eq!(suggestions.highlighted(), Some(0));
        suggestions.up();
        assert_eq!(suggestions.highlighted(), None, "Up from the first row");
        suggestions.down();
        suggestions.typed();
        assert_eq!(
            suggestions.highlighted(),
            None,
            "typing gives the keys back to the field"
        );
    }

    #[test]
    fn targets_found_in_the_app_show_as_hits_do() {
        let target = |label: &str| HitTarget {
            icon: crate::icons::REPOSITORY,
            label: label.into(),
            detail: String::new(),
            code: false,
            action: Action::OpenRepo(label.into()),
        };
        let mut suggestions = shown();
        suggestions.down();
        suggestions.show_targets(
            " al ",
            vec![("Recent", vec![target("alpha"), target("salt")])],
        );
        assert!(suggestions.is_open());
        assert_eq!(
            suggestions.highlighted(),
            None,
            "a new list starts at the field"
        );
        assert_eq!(suggestions.groups().len(), 1);
        suggestions.down();
        suggestions.down();
        assert_eq!(
            suggestions.chosen().map(|t| t.action.clone()),
            Some(Action::OpenRepo("salt".into()))
        );
        suggestions.close();
        assert!(
            suggestions.reopen("al"),
            "the same text shows the list again"
        );
    }

    fn hit(label: &str, detail: &str) -> HitTarget {
        HitTarget {
            icon: crate::icons::REPOSITORY,
            label: label.into(),
            detail: detail.into(),
            code: false,
            action: Action::OpenRepo(label.into()),
        }
    }

    #[test]
    fn the_list_shows_only_the_rows_that_fit_whole() {
        let notes: Vec<HitTarget> = (0..4).map(|n| hit(&format!("n{n}"), "text")).collect();
        let groups = vec![("Notes", notes.clone())];
        // 820 high: 328 for the list, 16 of padding, a heading of 48 and
        // rows of 52: 5 rows would need 324.
        assert_eq!(fit(&groups, 0, 820.0), [4]);
        assert_eq!(fit(&groups, 0, 600.0), [3]);
        // A first row needs 16 + 48 + 52 = 116 of the list, a window of 290:
        // in a lower one the first row is all there is.
        assert_eq!(fit(&groups, 0, 100.0), [1]);
    }

    #[test]
    fn a_question_shows_several_notes_in_a_window_of_normal_height() {
        let several = |name: &str, detail: &str| -> Vec<HitTarget> {
            (0..4).map(|n| hit(&format!("{name}{n}"), detail)).collect()
        };
        let groups = vec![
            ("Notes", several("note", "text")),
            ("Symbols", several("symbol", "app::x")),
            ("Files", several("src/f", "")),
        ];
        assert_eq!(fit(&groups, 0, 820.0), [3, 1, 0]);
        // A higher window has room for every kind, then for more of each.
        assert_eq!(fit(&groups, 0, 1040.0), [3, 1, 1]);
        assert_eq!(fit(&groups, 0, 1400.0), [3, 3, 2]);
        // The name of a symbol was typed: its group leads.
        assert_eq!(fit(&groups, 1, 820.0), [1, 3, 0]);
    }

    #[test]
    fn a_heading_is_never_the_last_line_of_the_list() {
        // The shot of the bug: four notes fill 16 + 48 + 4 * 52 = 272 of 328,
        // and a heading with its row needs 84 more.
        let notes: Vec<HitTarget> = (0..4).map(|n| hit(&format!("n{n}"), "text")).collect();
        let symbols = vec![hit("paths", ""), hit("path_of", "")];
        let groups = vec![("Notes", notes), ("Symbols", symbols)];
        let shown = fit(&groups, 0, 820.0);
        // The notes lead: three of them (220), and the symbols' first row
        // (304) still fits after them. Nothing more does.
        assert_eq!(shown, [3, 1]);
        // In a lower window a group that cannot show a row shows no heading.
        assert_eq!(fit(&groups, 0, 600.0), [1, 2]);
        assert_eq!(fit(&groups, 0, 400.0), [1, 0]);
    }

    #[test]
    fn a_window_too_low_still_shows_the_first_row() {
        let groups = vec![("Notes", Vec::new()), ("Files", vec![hit("a", "")])];
        assert_eq!(fit(&groups, 0, 0.0), [0, 1]);
        assert_eq!(fit(&[], 0, 800.0), Vec::<usize>::new());
    }

    #[test]
    fn the_keys_stop_at_the_last_row_the_list_shows() {
        let mut suggestions = shown();
        suggestions.set_shown(Some(vec![1, 0, 1]));
        suggestions.down();
        suggestions.down();
        suggestions.down();
        assert_eq!(suggestions.highlighted(), Some(1));
        // The second row is the file: the symbol between them has none.
        assert_eq!(
            suggestions.chosen().map(|hit| hit.action.clone()),
            Some(Action::File("src/okx.py".into()))
        );
        suggestions.set_shown(None);
        suggestions.down();
        assert_eq!(suggestions.highlighted(), Some(2));
    }

    #[test]
    fn an_empty_list_has_nowhere_to_go() {
        let mut suggestions = Suggestions::default();
        suggestions.typed();
        suggestions.show("zzz", &json!([]));
        assert!(suggestions.is_open());
        suggestions.down();
        assert_eq!(suggestions.highlighted(), None);
    }

    #[test]
    fn hits_that_come_after_the_focus_left_open_no_list() {
        let mut suggestions = Suggestions::default();
        assert!(!suggestions.reopen("home"));
        suggestions.typed();
        suggestions.blur();
        assert!(!suggestions.waiting());
        suggestions.show(
            "home",
            &json!([{"kind": "note", "key": "Home.md", "title": "Home"}]),
        );
        assert!(!suggestions.is_open());
        assert!(suggestions.reopen("home"));
    }

    #[test]
    fn the_list_comes_back_only_for_the_text_it_was_for() {
        let mut suggestions = shown();
        suggestions.down();
        suggestions.close();
        assert!(!suggestions.is_open());
        assert_eq!(suggestions.highlighted(), None);
        assert!(!suggestions.reopen("okx rest"));
        assert!(suggestions.reopen("okx"));
        suggestions.clear();
        assert!(!suggestions.reopen(""));
        assert!(suggestions.groups().is_empty());
    }
}
