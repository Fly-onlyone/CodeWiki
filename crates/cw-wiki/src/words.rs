//! The small words a note is written with: names in title case, counts with
//! their noun, lists joined with "and". The planner, the renderer and the
//! file-level map share them, so they stand apart from all three.

use cw_vault::lint::is_line_ref;

use crate::workflows::is_invisible;

/// `hash` -> `Hash`, `note_lifecycle` -> `Note Lifecycle`.
pub(crate) fn title_case(snake: &str) -> String {
    snake
        .split(['_', '-'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` as one line, its line ends, tabs and runs of spaces made single
/// spaces.
pub(crate) fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || is_invisible(c) {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text` in a code span, whatever it holds: a backtick becomes an
/// apostrophe, a line break a space, an empty text `(empty)`, and a text
/// that would read as a file with a line number gets a space at its end.
pub(crate) fn span(text: &str) -> String {
    let mut flat = one_line(&text.replace('`', "'"));
    if flat.is_empty() {
        flat = "(empty)".into();
    }
    if is_line_ref(&flat) {
        flat.push(' ');
    }
    format!("`{flat}`")
}

/// Whether `c` is an invisible character that a name has no use for. The
/// joiners (U+200C, U+200D) and the variation selectors belong to ordinary
/// names: Persian and Indic words, emoji.
fn is_hidden_mark(c: char) -> bool {
    is_invisible(c)
        && !matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
}

/// A folder or file name as a title holds it. A name that cannot start a
/// comment, a formula or a code span is left as it is. Else a backtick is an
/// apostrophe, a control or hidden character is a space, every `%` of a
/// name with `%%` is a space, every `$` of a name with two or more is a
/// space, and runs of spaces are one.
pub(crate) fn title_safe(name: &str) -> String {
    let marks_percent = name.contains("%%");
    let marks_dollar = name.matches('$').count() >= 2;
    let unsafe_char = |c: char| {
        c == '`'
            || c.is_control()
            || is_hidden_mark(c)
            || (marks_percent && c == '%')
            || (marks_dollar && c == '$')
    };
    if !name.contains(unsafe_char) {
        return name.to_string();
    }
    let replaced: String = name
        .chars()
        .map(|c| match c {
            '`' => '\'',
            c if unsafe_char(c) => ' ',
            c => c,
        })
        .collect();
    replaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A path in a code span. A path stands as it is; one with a backtick, a
/// control or invisible character, or one that reads as a file with a line
/// number, goes through [`span`], so that the rest of its name cannot read as
/// a tag or a link.
pub(crate) fn path_span(path: &str) -> String {
    if path.contains(|c: char| c == '`' || c.is_control() || is_hidden_mark(c)) || is_line_ref(path)
    {
        span(path)
    } else {
        format!("`{path}`")
    }
}

/// `a`, `a and b`, `a, b, and c`.
pub(crate) fn join_and(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// `1 module`, `3 modules`.
pub(crate) fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_cases_identifiers() {
        assert_eq!(title_case("hash"), "Hash");
        assert_eq!(title_case("note_lifecycle"), "Note Lifecycle");
        assert_eq!(title_case("cw-core"), "Cw Core");
    }

    #[test]
    fn a_title_keeps_a_name_as_it_is_unless_it_can_break_the_note() {
        for name in [
            "models",
            "a  b",
            "50%",
            "a%b",
            "$x",
            "a b.c-d_e",
            "日本",
            "⚠️-x",
            "می\u{200c}خواهم",
            "👨\u{200d}👩\u{200d}👧",
        ] {
            assert_eq!(title_safe(name), name);
        }
        assert_eq!(title_safe("a`b"), "a'b");
        assert_eq!(title_safe("a\nb\u{202e}c"), "a b c");
        assert_eq!(title_safe("a%%b"), "a b");
        assert_eq!(title_safe("100%%"), "100");
        assert_eq!(title_safe("$x$"), "x");
        assert_eq!(title_safe("a$b$c`d"), "a b c'd");
    }

    #[test]
    fn a_path_span_changes_only_a_path_that_can_break_a_note() {
        for path in [
            "docs/⚠️-x.md",
            "docs/می\u{200c}خواهم.md",
            "docs/👨\u{200d}👩\u{200d}👧.md",
            "src/a b.rs",
            "a.b/c-d_e+f@g.rs",
            "src/ünï/日本.rs",
            ".github/workflows/ci.yml",
            "src/v1.2/x:y",
        ] {
            assert_eq!(path_span(path), format!("`{path}`"), "{path}");
        }
        assert_eq!(path_span("a`b #x.yml"), "`a'b #x.yml`");
        assert_eq!(path_span("a\nb.rs"), "`a b.rs`");
        assert_eq!(path_span("a\u{202e}b.rs"), "`a b.rs`");
        assert_eq!(path_span("src/v1.2:3"), "`src/v1.2:3 `");
    }

    #[test]
    fn counts_and_lists() {
        assert_eq!(count(1, "module"), "1 module");
        assert_eq!(count(3, "module"), "3 modules");
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(join_and(&names(&["a", "b"])), "a and b");
        assert_eq!(join_and(&names(&["a", "b", "c"])), "a, b, and c");
    }
}
