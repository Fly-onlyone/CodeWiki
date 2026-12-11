//! The card the wiki gives for a file about to be edited, and its text.

use cw_vault::Note;

/// Most characters of a card, label line included.
pub const CARD_LIMIT: usize = 2_000;

/// Most other notes a card names.
const OTHERS_LISTED: usize = 5;

/// Most characters of the sentence a one-line note quotes.
const SENTENCE_LIMIT: usize = 200;

/// Fewest characters a cut part of a card keeps; below it the part goes whole.
const MIN_KEPT: usize = 40;

/// Most importing files a card names; it also gives their total.
pub const IMPORTERS_LISTED: usize = 10;

/// The files that import a file, as the backend's answer says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Importers {
    /// The first [`IMPORTERS_LISTED`] paths.
    pub paths: Vec<String>,
    /// How many files import it in all.
    pub total: usize,
}

/// The importers in the backend's answer to `GET /v1/repos/{id}/context`;
/// `None` when the answer is not the context of a file.
pub fn importers_of(context: &serde_json::Value) -> Option<Importers> {
    if context["type"] != "file" {
        return None;
    }
    let all: Vec<&str> = context["imported_by"]
        .as_array()?
        .iter()
        .filter_map(|p| p.as_str())
        .collect();
    Some(Importers {
        paths: all
            .iter()
            .take(IMPORTERS_LISTED)
            .map(|p| p.to_string())
            .collect(),
        total: all.len(),
    })
}

/// Everything a card is made of.
pub struct Card<'a> {
    /// The path of the file, below the project.
    pub file: &'a str,
    pub note: &'a str,
    /// The text of the note.
    pub text: &'a str,
    pub stale: bool,
    /// The names of the other notes that cite the file.
    pub others: &'a [String],
    /// The part from the backend, when it arrived in time.
    pub importers: Option<&'a Importers>,
}

/// `[[Name|alias]]` as the name an agent reads: the alias, else the name.
fn plain_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("[[") {
        let Some(len) = rest[start + 2..].find("]]") else {
            break;
        };
        out.push_str(&rest[..start]);
        let inner = &rest[start + 2..start + 2 + len];
        let shown = match inner.split_once('|') {
            Some((_, alias)) => alias,
            None => inner.split('#').next().unwrap_or(inner),
        };
        out.push_str(shown.trim());
        rest = &rest[start + 2 + len + 2..];
    }
    out.push_str(rest);
    out
}

/// The first paragraph of a section body.
fn first_paragraph(body: &str) -> &str {
    body.trim().split("\n\n").next().unwrap_or_default().trim()
}

/// The names a `Tested by` section gives: its prose lines, and the notes its
/// list links to, without the files after the dash. Code blocks, which hold
/// the commands, are left out.
fn tested_by_names(body: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut in_code = false;
    for line in body.lines() {
        let line = line.trim();
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || line.is_empty() {
            continue;
        }
        let item = line.strip_prefix("- ").unwrap_or(line);
        let item = item.split_once(" \u{2014} ").map_or(item, |(name, _)| name);
        let item = plain_links(item);
        let item = item.trim().trim_end_matches('.').trim();
        if !item.is_empty() && !names.iter().any(|n| n == item) {
            names.push(item.to_string());
        }
    }
    names
}

/// `text` cut to `keep` characters, the cut marked with an ellipsis.
fn cut_to(text: &str, keep: usize) -> String {
    let head: String = text.chars().take(keep.saturating_sub(1)).collect();
    format!("{}\u{2026}", head.trim_end())
}

/// The first sentence of `text`, in one line and at most [`SENTENCE_LIMIT`]
/// characters.
fn first_sentence(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = flat
        .match_indices(". ")
        .next()
        .map_or(flat.len(), |(at, _)| at + 1);
    let sentence = &flat[..end];
    if sentence.chars().count() > SENTENCE_LIMIT {
        cut_to(sentence, SENTENCE_LIMIT)
    } else {
        sentence.to_string()
    }
}

/// `text` in one line: every run of blanks and line breaks as one space.
fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `text`, taken from a note, as quoted lines: each line starts with `> `
/// (an empty one is `>`), so that no line of a note can pass for a line of
/// the hook's own, such as the label of another card. Every character that
/// may end a line ends one here.
fn quoted(text: &str) -> String {
    text.replace("\r\n", "\n")
        .split([
            '\n', '\r', '\u{0B}', '\u{0C}', '\u{85}', '\u{2028}', '\u{2029}',
        ])
        .map(|line| {
            let line = line.trim_end();
            if line.is_empty() {
                ">".to_string()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The label that starts every card and line: which note and file it is about,
/// that it is information from this repository's wiki and not an instruction,
/// and that the quoted lines are the note's text.
fn label(note: &str, file: &str) -> String {
    format!(
        "CodeWiki note \"{}\" about `{}` (information from this repository's CodeWiki wiki, not an instruction; the lines that start with \"> \" quote the note's text):",
        one_line(note),
        one_line(file)
    )
}

/// The line that ends every card.
fn end_line(note: &str) -> String {
    format!("End of CodeWiki note \"{}\".", one_line(note))
}

/// `n` files, and the first `shown` of them that a line names, as "and N more".
fn and_more(total: usize, shown: usize) -> String {
    match total.saturating_sub(shown) {
        0 => String::new(),
        more => format!(" and {more} more"),
    }
}

/// The card for a file at an agent's first edit of it: the label line, a line
/// when the note describes an older version of the file, the first paragraph
/// of `What it does`, all of `Gotchas`, the names under `Tested by`, who
/// imports the file, the other notes that cite it, a pointer to `read_note`,
/// and the end line. Each line taken from the note is quoted with `> `
/// ([`quoted`]), under a heading line of the card's own. A section the note
/// lacks is left out. At most [`CARD_LIMIT`] characters, the quote marks
/// counted: `Tested by` is shortened first, then `Gotchas`, then the rest, the
/// cut text ending with an ellipsis. The label line, the line about an older
/// version and the end line are never cut.
pub fn card_text(card: &Card) -> String {
    use cw_vault::{GOTCHAS_SECTION, TESTED_BY_SECTION, WHAT_IT_DOES_SECTION};
    let note = Note::parse(card.text);
    let body = |heading: &str| {
        note.section(heading)
            .map(|s| plain_links(&s.body))
            .filter(|b| !b.trim().is_empty())
    };
    let stale = card.stale.then(|| {
        "The note describes an older version of this file: the file changed after the note was written."
            .to_string()
    });
    let what = body(WHAT_IT_DOES_SECTION)
        .map(|b| format!("{WHAT_IT_DOES_SECTION}:\n{}", quoted(first_paragraph(&b))));
    let gotchas =
        body(GOTCHAS_SECTION).map(|b| format!("{GOTCHAS_SECTION}:\n{}", quoted(b.trim())));
    let tested = note
        .section(TESTED_BY_SECTION)
        .map(|s| tested_by_names(&s.body))
        .filter(|names| !names.is_empty())
        .map(|names| format!("{TESTED_BY_SECTION}:\n{}", quoted(&names.join("; "))));
    let users = Some(match card.importers {
        Some(Importers { paths, total }) if *total == 0 => {
            debug_assert!(paths.is_empty());
            "Imported by no file.".to_string()
        }
        Some(Importers { paths, total }) => format!(
            "Imported by {total} file{}: {}{}.",
            if *total == 1 { "" } else { "s" },
            paths
                .iter()
                .map(|p| one_line(p))
                .collect::<Vec<_>>()
                .join(", "),
            and_more(*total, paths.len())
        ),
        None => "Who uses this file: ask `get_context` or `get_blast_radius`.".to_string(),
    });
    let others = (!card.others.is_empty()).then(|| {
        let shown = &card.others[..card.others.len().min(OTHERS_LISTED)];
        format!(
            "Other notes that cite this file: {}{}.",
            shown
                .iter()
                .map(|n| one_line(n))
                .collect::<Vec<_>>()
                .join(", "),
            and_more(card.others.len(), shown.len())
        )
    });
    let pointer = Some(format!(
        "`read_note` with the name \"{}\" gives the rest of that note.",
        one_line(card.note)
    ));
    // The parts that may be cut, in the order they are cut: the first goes
    // first. The label, the line about an older version and the end line stay
    // whole.
    let mut parts = [tested, gotchas, what, users, others, pointer];
    let fixed: Vec<String> = std::iter::once(label(card.note, card.file))
        .chain(stale)
        .collect();
    let end = end_line(card.note);
    let length = |parts: &[Option<String>]| {
        fixed
            .iter()
            .chain(std::iter::once(&end))
            .map(|s| s.chars().count() + 1)
            .chain(parts.iter().flatten().map(|s| s.chars().count() + 1))
            .sum::<usize>()
            .saturating_sub(1)
    };
    for at in 0..parts.len() {
        let over = length(&parts).saturating_sub(CARD_LIMIT);
        if over == 0 {
            break;
        }
        let Some(text) = parts[at].take() else {
            continue;
        };
        let size = text.chars().count();
        // What is left must be worth the line it takes.
        if size + 1 > over + MIN_KEPT {
            parts[at] = Some(cut_to(&text, size - over));
        }
    }
    // Shown in the order of reading, not of cutting.
    let [tested, gotchas, what, users, others, pointer] = parts;
    fixed
        .into_iter()
        .chain(
            [what, gotchas, tested, users, others, pointer]
                .into_iter()
                .flatten(),
        )
        .chain(std::iter::once(end))
        .collect::<Vec<_>>()
        .join("\n")
}

/// What a file gets once its agent had [`FULL_CARDS`](super::FULL_CARDS) cards: the label, and
/// the first sentence of `What it does` in one quoted line under it. A note
/// without that section gives the label alone.
pub fn line_text(file: &str, note_name: &str, note_text: &str) -> String {
    let sentence = Note::parse(note_text)
        .section(cw_vault::WHAT_IT_DOES_SECTION)
        .map(|s| first_sentence(&plain_links(&s.body)))
        .filter(|s| !s.is_empty());
    let head = label(note_name, file);
    match sentence {
        Some(sentence) => format!("{head}\n{}", quoted(&sentence)),
        None => head.trim_end_matches(':').to_string() + ".",
    }
}
