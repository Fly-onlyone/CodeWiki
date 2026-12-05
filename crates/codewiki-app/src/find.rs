//! Finding text: where a query occurs in a string, ignoring case.
//!
//! Lower-casing can change a text's length (`İ` becomes two characters,
//! three bytes), so the query is looked for in a lower-cased copy and every
//! match is mapped back to the original: each range returned indexes the
//! string that was searched, on character boundaries, whatever is in it.
//! A match that starts or ends inside what one character lower-cased to
//! takes that whole character.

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

#[cfg(test)]
mod tests {
    use super::*;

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
