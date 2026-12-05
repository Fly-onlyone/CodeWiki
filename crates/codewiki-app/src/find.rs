//! Finding text: where a query occurs in a string, ignoring case.
//!
//! Lower-casing can change a text's length (`İ` becomes two characters,
//! three bytes), so the query is looked for in a lower-cased copy and every
//! match is mapped back to the original: each range returned indexes the
//! string that was searched, on character boundaries, whatever is in it.
//! A match that starts or ends inside what one character lower-cased to
//! takes that whole character.
//!
//! The sidebar's filter matches with [`first`] and [`word_start`]; find in
//! note (Ctrl+F) keeps its place among the matches in a [`Finder`], over the
//! text the note's view renders (`TextViewState::rendered_text`), whose
//! byte ranges its highlights take.

use std::ops::Range;

/// Where a word of a folder path starts: after one of these.
pub const WORD_BREAKS: [char; 6] = ['\\', '/', '-', '_', '.', ' '];

/// `text` lower-cased one character at a time, with, for each byte of the
/// result, the character of `text` it came from.
struct Folded {
    text: String,
    /// For each byte of `text`: the range of its character in the original,
    /// and whether it is the first byte that character lower-cased to.
    origin: Vec<(Range<usize>, bool)>,
}

fn fold(text: &str) -> Folded {
    let mut folded = Folded {
        text: String::with_capacity(text.len()),
        origin: Vec::with_capacity(text.len()),
    };
    for (at, c) in text.char_indices() {
        let range = at..at + c.len_utf8();
        let before = folded.text.len();
        folded.text.extend(c.to_lowercase());
        for byte in before..folded.text.len() {
            folded.origin.push((range.clone(), byte == before));
        }
    }
    folded
}

/// Every place `query` occurs in `text`, ignoring case, first to last and
/// not overlapping, as byte ranges of `text`. An empty query occurs nowhere.
pub fn matches(text: &str, query: &str) -> Vec<Range<usize>> {
    let query: String = query.chars().flat_map(char::to_lowercase).collect();
    if query.is_empty() {
        return Vec::new();
    }
    let folded = fold(text);
    let mut found: Vec<Range<usize>> = Vec::new();
    for (at, hit) in folded.text.match_indices(query.as_str()) {
        let end = at + hit.len();
        let start = folded.origin[at].0.start;
        let end = match folded.origin.get(end) {
            None => text.len(),
            // The match ends where a character of the original starts.
            Some((range, true)) => range.start,
            // Inside what one character lower-cased to: all of it.
            Some((range, false)) => range.end,
        };
        // Two matches inside what one character became are one.
        if found.last().is_some_and(|last| start < last.end) {
            continue;
        }
        found.push(start..end);
    }
    found
}

/// The first place `query` occurs in `text`, ignoring case.
pub fn first(text: &str, query: &str) -> Option<Range<usize>> {
    matches(text, query).into_iter().next()
}

/// The first place `query` occurs in the folder path `path`, ignoring case,
/// where a folder name, or a word in one, starts with it: the folders every
/// path goes through, such as `AppData\Local`, would otherwise match a
/// query as short as "al". A query that holds a separator, such as
/// `src\api`, names a piece of the path and matches anywhere in it.
pub fn word_start(path: &str, query: &str) -> Option<Range<usize>> {
    let anywhere = query.contains(['\\', '/']);
    matches(path, query)
        .into_iter()
        .find(|hit| anywhere || hit.start == 0 || path[..hit.start].ends_with(WORD_BREAKS))
}

/// Where find in note stands: the matches of its query in the text it last
/// searched, and the one it is at.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Finder {
    matches: Vec<Range<usize>>,
    at: usize,
    /// The text to search is not there yet: the counter says nothing
    /// rather than "No results".
    waiting: bool,
}

impl Finder {
    /// Search `text` for `query` anew, at its first match.
    pub fn search(&mut self, text: &str, query: &str) {
        self.matches = matches(text, query);
        self.at = 0;
        self.waiting = false;
    }

    /// Search `text`, the same note's text built again, for `query`, and
    /// stay at the match of the same number when it is still there, else at
    /// the last; a text with no match keeps the number for the next one.
    /// Whether the current match is to be brought into view: there was no
    /// match before and there is one now, as when a long note's text, which
    /// is parsed off the UI thread, arrives after the search began.
    pub fn search_again(&mut self, text: &str, query: &str) -> bool {
        let had = !self.matches.is_empty();
        self.matches = matches(text, query);
        if let Some(last) = self.matches.len().checked_sub(1) {
            self.at = self.at.min(last);
        }
        self.waiting = false;
        !had && !self.matches.is_empty()
    }

    /// Forget every match while the text to search for another note is not
    /// there yet; the counter says nothing until it is searched.
    pub fn wait(&mut self) {
        *self = Self {
            waiting: true,
            ..Self::default()
        };
    }

    /// Forget every match.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Every match, first to last.
    pub fn matches(&self) -> &[Range<usize>] {
        &self.matches
    }

    /// The number of the match it is at, from 0; `None` with no match.
    pub fn at(&self) -> Option<usize> {
        (self.at < self.matches.len()).then_some(self.at)
    }

    /// The match it is at.
    pub fn current(&self) -> Option<Range<usize>> {
        self.matches.get(self.at).cloned()
    }

    /// On to the next match, from the last back to the first.
    pub fn next(&mut self) {
        if !self.matches.is_empty() {
            self.at = (self.at + 1) % self.matches.len();
        }
    }

    /// Back to the previous match, from the first round to the last.
    pub fn previous(&mut self) {
        if !self.matches.is_empty() {
            self.at = (self.at + self.matches.len() - 1) % self.matches.len();
        }
    }

    /// What the find bar's counter says for `query`: "3/12", "No results",
    /// or nothing while the query is empty or the text is not there yet.
    pub fn label(&self, query: &str) -> String {
        match self.at() {
            _ if query.is_empty() => String::new(),
            None if self.waiting => String::new(),
            Some(at) => format!("{}/{}", at + 1, self.matches.len()),
            None => "No results".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_finder_steps_through_its_matches_and_wraps_around() {
        let mut finder = Finder::default();
        assert_eq!(finder.label(""), "");
        finder.search("one two one three ONE", "one");
        assert_eq!(finder.matches(), [0..3, 8..11, 18..21]);
        assert_eq!((finder.at(), finder.label("one")), (Some(0), "1/3".into()));
        finder.next();
        finder.next();
        assert_eq!(finder.current(), Some(18..21));
        finder.next();
        assert_eq!(finder.label("one"), "1/3", "after the last comes the first");
        finder.previous();
        assert_eq!(
            finder.label("one"),
            "3/3",
            "before the first comes the last"
        );
        finder.previous();
        assert_eq!(finder.current(), Some(8..11));
    }

    #[test]
    fn a_query_with_no_match_says_so_and_does_not_move() {
        let mut finder = Finder::default();
        finder.search("abc", "zzz");
        assert_eq!(finder.label("zzz"), "No results");
        assert_eq!((finder.at(), finder.current()), (None, None));
        finder.next();
        finder.previous();
        assert_eq!(finder.at(), None);
        // An empty query finds nothing, and the counter says nothing.
        finder.search("abc", "");
        assert!(finder.matches().is_empty());
        assert_eq!(finder.label(""), "");
    }

    #[test]
    fn text_built_again_keeps_the_place_when_it_can() {
        let mut finder = Finder::default();
        finder.search("a a a a", "a");
        finder.next();
        finder.next();
        assert!(!finder.search_again("a a a a a", "a"), "in view already");
        assert_eq!(finder.at(), Some(2), "the same match");
        finder.search_again("a a", "a");
        assert_eq!(finder.at(), Some(1), "the last there is");
        finder.search_again("b", "a");
        assert_eq!(finder.at(), None);
        // Matches that come back keep the number and are brought into view.
        assert!(finder.search_again("a a a", "a"));
        assert_eq!(finder.at(), Some(1));
        // A new search starts at the first match.
        finder.search("a a a", "a");
        finder.next();
        finder.search("a a a", "a");
        assert_eq!(finder.at(), Some(0));
        finder.clear();
        assert_eq!(finder, Finder::default());
    }

    #[test]
    fn a_long_note_parsed_late_shows_its_first_match_and_says_nothing_meanwhile() {
        let mut finder = Finder::default();
        // Another note whose text is not parsed yet: no "No results".
        finder.wait();
        assert_eq!((finder.at(), finder.label("graph")), (None, String::new()));
        // Its text arrives: the first match, brought into view.
        assert!(finder.search_again("graph and graph", "graph"));
        assert_eq!(finder.label("graph"), "1/2");
        // Searched for real, a text with no match says so.
        finder.search("nothing here", "graph");
        assert_eq!(finder.label("graph"), "No results");
    }

    #[test]
    fn a_rebuilt_view_of_the_same_note_keeps_the_place() {
        let mut finder = Finder::default();
        finder.search("a a a a a", "a");
        for _ in 0..3 {
            finder.next();
        }
        assert_eq!(finder.label("a"), "4/5");
        // The note reloaded: the same text in a new view keeps "4/5".
        assert!(!finder.search_again("a a a a a", "a"));
        assert_eq!(finder.label("a"), "4/5");
        // Fewer matches now: the last there is.
        finder.search_again("a a", "a");
        assert_eq!(finder.label("a"), "2/2");
    }

    /// The text of each match.
    fn found<'a>(text: &'a str, query: &str) -> Vec<&'a str> {
        matches(text, query)
            .into_iter()
            .map(|range| &text[range])
            .collect()
    }

    #[test]
    fn matches_ignore_case_and_do_not_overlap() {
        assert_eq!(
            found("Graph graph GRAPH", "graph"),
            ["Graph", "graph", "GRAPH"]
        );
        assert_eq!(matches("aaaa", "aa"), [0..2, 2..4]);
        assert_eq!(found("Sync wiki", "WIKI"), ["wiki"]);
        assert!(matches("Sync wiki", "zzz").is_empty());
    }

    #[test]
    fn an_empty_query_finds_nothing() {
        assert!(matches("anything", "").is_empty());
        assert!(matches("", "").is_empty());
        assert!(matches("", "a").is_empty());
        assert_eq!(first("anything", ""), None);
    }

    #[test]
    fn ranges_index_the_original_text_when_lower_casing_changes_lengths() {
        // `İ` (2 bytes) lower-cases to `i` and a combining dot (3 bytes).
        let text = "İstanbul and istanbul";
        let hits = matches(text, "stanbul");
        assert_eq!(hits.len(), 2);
        for hit in &hits {
            assert!(text.is_char_boundary(hit.start) && text.is_char_boundary(hit.end));
            assert_eq!(&text[hit.clone()], "stanbul");
        }
        // Matching the first letter alone takes the whole `İ`.
        assert_eq!(found("İx", "i"), ["İ"]);
        // Text after a character that grew is found where it is.
        let text = "ÀÉÎ Ωmega café";
        assert_eq!(found(text, "ωMEGA"), ["Ωmega"]);
        assert_eq!(found(text, "CAFÉ"), ["café"]);
        assert_eq!(found("中文粗体", "粗"), ["粗"]);
        // A capital that lower-cases to the same length.
        assert_eq!(found("ÄBC äbc", "äb"), ["ÄB", "äb"]);
    }

    #[test]
    fn a_folder_matches_where_a_word_of_it_starts() {
        assert_eq!(word_start("crates/cw-core", "core"), Some(10..14));
        assert_eq!(word_start("crates/cw-core", "CW"), Some(7..9));
        assert_eq!(word_start("crates/cw-core", "ore"), None);
        assert_eq!(word_start(r"d:\src\my_app.core", "core"), Some(14..18));
        // With a separator the query matches anywhere.
        assert_eq!(word_start("crates/cw-core", "s/cw"), Some(5..9));
        assert_eq!(word_start("crates/cw-core", ""), None);
    }
}
