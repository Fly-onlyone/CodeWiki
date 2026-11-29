//! The small words a note is written with: names in title case, counts with
//! their noun, lists joined with "and". The planner, the renderer and the
//! file-level map share them, so they stand apart from all three.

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
    fn counts_and_lists() {
        assert_eq!(count(1, "module"), "1 module");
        assert_eq!(count(3, "module"), "3 modules");
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(join_and(&names(&["a", "b"])), "a and b");
        assert_eq!(join_and(&names(&["a", "b", "c"])), "a, b, and c");
    }
}
