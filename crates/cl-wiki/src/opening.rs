//! The sentence under a note's title, taken from its explanation.
//!
//! Rules give every note one sentence. Where the code has a doc comment or a
//! manifest a description, it is the author's. Where it has none, rules can
//! say only what the thing is in the code (`AcpThread` struct defined in
//! `acp_thread` with 219 methods), which tells a newcomer nothing. When a
//! coding agent explained such a note, the first sentence of its `What it
//! does` takes that place. A sentence of the author's stays, and so does every
//! line of a note nobody explained.
//!
//! The sentence is derived: it is put in again whenever rules or an agent
//! write the note, so it never says something else than the explanation.

use crate::doctext::first_sentence;

/// The section whose first sentence opens the note.
const WHAT: &str = "What it does";
/// A sentence longer than this, in characters, is no title line.
const MAX_CHARS: usize = 240;

/// The sentences rules write when they know nothing but the kind of a thing,
/// with each code span as `` and each number as 0. `render::summary` and
/// `filemap` write them; a test there holds each of theirs against this.
pub(crate) fn says_only_the_kind(sentence: &str) -> bool {
    let shape = shape(sentence);
    let between = |start: &str, end: &str| {
        shape
            .strip_prefix(start)
            .and_then(|rest| rest.strip_suffix(end))
    };
    // A type: `X` struct defined in `m` with 3 methods.
    between("`` ", " defined in ``.").is_some_and(one_word)
        || between("`` ", " defined in `` with 0 methods.").is_some_and(one_word)
        || shape.starts_with("Module `` defining 0 items, including ")
        || shape == "Rust crate `` with 0 top-level modules."
        // Another language's package: Python package `x` with 3 modules.
        || ["module", "modules", "package", "packages"].iter().any(|part| {
            between("", &format!(" `` with 0 {part}."))
                .is_some_and(|what| !what.contains(['`', '.', ',']))
        })
        || shape.ends_with(" with 0 source files, mapped at file level.")
        || shape.ends_with(" with 0 source file, mapped at file level.")
        || shape.ends_with(" ``, imported by 0 source files.")
            && shape.starts_with("External ")
}

fn one_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_lowercase() || c == '_')
}

/// `text` with nothing in its code spans, and 0 for each number.
fn shape(text: &str) -> String {
    let mut out = String::new();
    for (at, part) in text.split('`').enumerate() {
        if at > 0 {
            out.push('`');
        }
        if at % 2 == 1 {
            continue;
        }
        for c in part.chars() {
            match c.is_ascii_digit() {
                true if out.ends_with('0') => {}
                true => out.push('0'),
                false => out.push(c),
            }
        }
    }
    out
}

/// The first sentence of an explanation as the line under a title: one
/// sentence of plain text, its links as words. `None` when the explanation
/// opens with something else, such as a list, or with too long a sentence.
fn opening(explanation: &str) -> Option<String> {
    let text = cl_vault::unlink_dead(explanation.trim(), |_| false);
    let listed = text.starts_with(['-', '*', '+', '|', '>', '#'])
        || text.starts_with("```")
        || text.starts_with(|c: char| c.is_ascii_digit());
    if listed {
        return None;
    }
    let sentence = first_sentence(&text);
    // "It has two parts:" goes on in the section, not here.
    let sentence = match sentence.strip_suffix(':') {
        Some(start) => format!("{}.", start.trim_end()),
        None => sentence,
    };
    let chars = sentence.chars().count();
    (chars > 1 && chars <= MAX_CHARS).then_some(sentence)
}

/// Where the sentence under the title of the note `text` is: its one line
/// that starts with `> ` right after the title, without the mark and the
/// line's end.
fn place(text: &str) -> Option<std::ops::Range<usize>> {
    let mut at = 0;
    let mut titled = false;
    let mut found = None;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let body = line.trim_end();
        match found {
            // A quote of several lines is not a rule's sentence.
            Some(_) if body.starts_with('>') => return None,
            Some(_) => return found,
            None if !titled => titled = body.starts_with("# "),
            None if body.is_empty() => {}
            None => found = Some(start + body.strip_prefix("> ").map(|_| 2)?..start + body.len()),
        }
    }
    found
}

/// The explanation of what the note is for, when an agent wrote it:
/// `written` are the sections that are an agent's.
fn explanation(text: &str, written: &[String]) -> Option<String> {
    written
        .iter()
        .any(|heading| heading == WHAT)
        .then_some(())?;
    let (_, sections) = cl_vault::note::split(text);
    let section = sections.into_iter().find(|s| s.heading == WHAT)?;
    opening(&section.body)
}

/// Whether the sentence under the title of `text` was taken from its
/// explanation.
pub(crate) fn taken(text: &str, written: &[String]) -> bool {
    place(text).is_some_and(|at| Some(&text[at]) == explanation(text, written).as_deref())
}

/// The note `text` with the first sentence of its explanation under its
/// title, where a rule could say only the kind of the thing there, or where
/// `always` says so: the sentence there came from the explanation before.
/// Nothing else changes, not even a line's end.
pub(crate) fn lead(text: &str, written: &[String], always: bool) -> String {
    match (place(text), explanation(text, written)) {
        (Some(at), Some(sentence)) if always || says_only_the_kind(&text[at.clone()]) => {
            format!("{}{sentence}{}", &text[..at.start], &text[at.end..])
        }
        _ => text.to_string(),
    }
}

/// The note `text`, which nobody edited, with the sentence it should have:
/// the one of `draft`, what rules write now, or its explanation's where that
/// says only the kind. An explanation that no longer opens with a sentence,
/// or whose link was renamed, leaves none of the old one.
pub(crate) fn settle(text: &str, draft: &str, written: &[String]) -> String {
    let (Some(at), Some(ruled)) = (place(text), place(draft)) else {
        return text.to_string();
    };
    let ruled = format!("{}{}{}", &text[..at.start], &draft[ruled], &text[at.end..]);
    lead(&ruled, written, false)
}

/// What is proposed to the owner of the note `current`, whose sentence is
/// theirs: it stays where rules could say only the kind of the thing.
pub(crate) fn keep(proposed: &str, current: &str) -> String {
    match (place(proposed), place(current)) {
        (Some(at), Some(own))
            if says_only_the_kind(&proposed[at.clone()])
                && !says_only_the_kind(&current[own.clone()]) =>
        {
            format!(
                "{}{}{}",
                &proposed[..at.start],
                &current[own],
                &proposed[at.end..]
            )
        }
        _ => proposed.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: &str = "---\ntags: [core]\n---\n\n# AcpThread\n\n> `AcpThread` struct defined in `acp_thread` with 219 methods.\n\n## What it does\n\n`AcpThread` is one [[Session|agent session]] as the app sees it. It holds the messages.\n\n## Source\n\n- `a.rs`\n";

    fn what() -> Vec<String> {
        vec![WHAT.to_string()]
    }

    #[test]
    fn an_explained_note_opens_with_its_explanation() {
        let note = lead(NOTE, &what(), false);
        assert_eq!(
            note,
            NOTE.replace(
                "> `AcpThread` struct defined in `acp_thread` with 219 methods.",
                "> `AcpThread` is one agent session as the app sees it."
            )
        );
        assert!(taken(&note, &what()));
        assert!(!taken(NOTE, &what()));
        // Once is enough: the next sync changes nothing.
        assert_eq!(lead(&note, &what(), false), note);
        // Line ends stay those of the file.
        let windows = NOTE.replace('\n', "\r\n");
        assert_eq!(lead(&windows, &what(), false), note.replace('\n', "\r\n"));
    }

    #[test]
    fn a_note_nobody_explained_and_a_sentence_of_the_author_stay() {
        // The section is a rule's, written from the doc comment.
        assert_eq!(lead(NOTE, &["How it works".to_string()], false), NOTE);
        assert_eq!(lead(NOTE, &[], false), NOTE);
        let documented = NOTE.replace(
            "`AcpThread` struct defined in `acp_thread` with 219 methods.",
            "One conversation with an agent.",
        );
        assert_eq!(lead(&documented, &what(), false), documented);
        // A quote its owner made longer is no rule's line.
        let longer = NOTE.replace("methods.\n", "methods.\n> More of mine.\n");
        assert_eq!(lead(&longer, &what(), false), longer);
    }

    #[test]
    fn a_new_explanation_replaces_the_sentence_the_old_one_gave() {
        let note = lead(NOTE, &what(), false);
        let again = note.replace(
            "is one [[Session|agent session]] as the app sees it",
            "keeps one talk",
        );
        assert!(!taken(&again, &what()));
        assert_eq!(lead(&again, &what(), false), again);
        assert!(lead(&again, &what(), true).contains("\n> `AcpThread` keeps one talk.\n"));
    }

    #[test]
    fn only_a_sentence_opens_a_note() {
        assert_eq!(
            opening("This crate gives the program its files:\n\n- icons").as_deref(),
            Some("This crate gives the program its files.")
        );
        assert_eq!(
            opening("Reads e.g. `a.b` files. Then stops.").as_deref(),
            Some("Reads e.g. `a.b` files.")
        );
        assert_eq!(opening("- a list\n- of things"), None);
        assert_eq!(opening("1. First this."), None);
        assert_eq!(opening("```mermaid\nA-->B\n```"), None);
        assert_eq!(opening(""), None);
        assert_eq!(opening(&"very ".repeat(60)), None);
    }

    #[test]
    fn a_sentence_that_says_more_than_the_kind_is_told_apart() {
        for kind in [
            "`Range` struct defined in `terminal`.",
            "`Terminal` struct defined in `terminal` with 93 methods.",
            "Module `a::b` defining 30 items, including `A`, `B`, and `C`.",
            "Rust crate `agent` with 14 top-level modules.",
            "Python package `zed_eval` with 2 modules.",
            "Kotlin and Java module `app` with 1 module.",
            "Go module `cli` with 3 packages.",
            "C# test project `Core.Tests` with 4 modules.",
            "SQL and Shell source folder `crates/collab` of `x` with 7 source files, mapped at file level.",
            "External crate `serde`, imported by 44 source files.",
        ] {
            assert!(says_only_the_kind(kind), "{kind}");
        }
        for more in [
            "`Range` is a stretch of text.",
            "Module for managing breakpoints in a project.",
            "Starts `git`, defined in `PATH`.",
            "The `render` module with 3 modules.",
            "Tests of the `agent` crate in `tests`: 3 files, 40 tests.",
            "A package of 3 modules, each with 2 packages.",
        ] {
            assert!(!says_only_the_kind(more), "{more}");
        }
    }
}
