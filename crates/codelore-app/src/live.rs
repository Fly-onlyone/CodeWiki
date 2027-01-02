//! The live pages: one symbol, one file, search results, hotspots, the theme
//! picker, a proposal, the result of a sync, the notes that wait for a coding
//! agent, what the software does, and Home, the page the app starts on. Like
//! the reports in `pages`, each turns what the backend sent into a [`Doc`].
//! These show code that the vault deliberately does not hold as notes.

use std::path::{Path, PathBuf};

use cl_core::auto_explain::Count;
use serde_json::Value;

use crate::doc::{
    Action, Aside, Block, Cell, Column, Doc, Line, Press, Row, Stat, Table, code, file, rich,
    strong, text,
};
use crate::icons;
use crate::mui::feedback::Tone;
use crate::settings::Category;

mod features;
mod home;

pub use features::*;
pub use home::*;

fn list(value: &Value) -> Vec<&Value> {
    value.as_array().into_iter().flatten().collect()
}

fn string<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

fn number(value: &Value) -> String {
    match value {
        Value::Null => "—".to_string(),
        other => other.to_string(),
    }
}

/// A row that opens a symbol, with its signature or relation under its name.
fn symbol_row(qualified: &str, detail: impl Into<String>) -> Row {
    let name = qualified.rsplit("::").next().unwrap_or(qualified);
    let row = Row::new(icons::SYMBOL, name, Action::Symbol(qualified.to_string())).code();
    let detail = detail.into();
    if detail.is_empty() {
        row
    } else {
        row.detail(detail)
    }
}

/// A row that opens a file.
fn file_row(path: &str) -> Row {
    Row::new(icons::FILE, path, Action::File(path.to_string())).code()
}

/// The file name of a note's vault path, without `.md`.
fn note_stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

/// Rows that open notes, named by the note's file name. The row opens the
/// note by its whole vault path: the backend finds a note by that or by its
/// bare name, and a folder path without `.md` is neither.
fn note_rows(paths: &Value) -> Vec<Row> {
    list(paths)
        .into_iter()
        .filter_map(Value::as_str)
        .map(|path| Row::new(icons::NOTE, note_stem(path), Action::Note(path.to_string())))
        .collect()
}

/// The kinds of search hit, in the order they are listed, with the heading
/// over each.
const HIT_GROUPS: [(&str, &str); 3] = [("note", "Notes"), ("symbol", "Symbols"), ("file", "Files")];

/// The plugin's command that explains waiting notes, as the alerts name it.
/// The line breaker may break after a `/`, which left "Run /" at a line's end
/// in a narrow window; the invisible word joiner keeps the command whole. An
/// alert's text cannot be selected, so it never reaches a clipboard.
pub(crate) const WRITE_NOTES: &str = "/\u{2060}codelore:write-notes";

/// The hits of `GET /search` that the app opens, under the heading of their
/// kind, in the order of [`HIT_GROUPS`] and then of the backend's ranking. A
/// kind with no hit has no group.
pub fn hit_groups(hits: &Value) -> Vec<(&'static str, Vec<HitTarget>)> {
    let hits = list(hits);
    HIT_GROUPS
        .into_iter()
        .filter_map(|(kind, heading)| {
            let targets: Vec<HitTarget> = hits
                .iter()
                .filter(|hit| hit["kind"] == kind)
                .filter_map(|hit| hit_target(hit))
                .collect();
            (!targets.is_empty()).then_some((heading, targets))
        })
        .collect()
}

/// Which of `groups`, made of `hits`, holds the best of them: the first one
/// the app opens.
pub fn best_group(hits: &Value, groups: &[(&'static str, Vec<HitTarget>)]) -> usize {
    list(hits)
        .iter()
        .find_map(|hit| {
            let (_, heading) = HIT_GROUPS.iter().find(|(kind, _)| hit["kind"] == *kind)?;
            groups.iter().position(|(group, _)| group == heading)
        })
        .unwrap_or(0)
}

/// What a search hit opens, and how a list names it.
#[derive(Debug, Clone, PartialEq)]
pub struct HitTarget {
    pub icon: icons::Glyph,
    pub label: String,
    /// A line under the label: the sentence of the note, or the symbol's
    /// qualified name. Empty when there is none.
    pub detail: String,
    /// The label is code: a symbol or a path.
    pub code: bool,
    pub action: Action,
}

/// What `hit`, one result of `GET /search`, opens; `None` for a kind of hit
/// the app does not open.
pub fn hit_target(hit: &Value) -> Option<HitTarget> {
    let key = string(hit, "key");
    let (icon, label, detail, code, action) = match string(hit, "kind") {
        "note" => {
            let title = hit["title"]
                .as_str()
                .filter(|title| !title.is_empty())
                .unwrap_or(note_stem(key));
            // A map's title is the vault's: "Core / agent — Map of Content".
            let (icon, label) = match note_stem(key) {
                "_index" => (icons::OVERVIEW, crate::names::note_name(key)),
                crate::WIKI_MAP => (icons::MAP, crate::names::note_name(key)),
                _ => (icons::NOTE, title.to_string()),
            };
            (
                icon,
                label,
                match string(hit, "says") {
                    // A backend of before the sentence came with a hit, or a
                    // note without one.
                    "" => without_title(plain_snippet(string(hit, "snippet")), title),
                    says => plain_snippet(says),
                },
                false,
                Action::Note(key.to_string()),
            )
        }
        "symbol" => (
            icons::SYMBOL,
            key.rsplit("::").next().unwrap_or(key).to_string(),
            key.to_string(),
            true,
            Action::Symbol(key.to_string()),
        ),
        "file" => (
            icons::FILE,
            key.to_string(),
            String::new(),
            true,
            Action::File(key.to_string()),
        ),
        _ => return None,
    };
    Some(HitTarget {
        icon,
        label,
        detail,
        code,
        action,
    })
}

/// The Markdown of a note's search snippet as plain text on one line: no
/// frontmatter, heading or quote marks, list bullets, rules, table pipes,
/// link brackets, code ticks or `**` emphasis. A snippet is a window of the note, with its lines
/// kept (a text match) or flattened (the opening of a note only the embedder
/// found), so a block or link it cuts off keeps its text.
pub fn plain_snippet(snippet: &str) -> String {
    let mut text = snippet.trim_start();
    if let Some(rest) = text.strip_prefix("---") {
        // Frontmatter with its closing fence: none of it is prose.
        text = match rest.find("---") {
            Some(end) => &rest[end + 3..],
            None => rest,
        };
    }
    let unlinked = unlink(text);
    let marks = |c: char| matches!(c, '#' | '>' | '-' | '*' | '+' | '|' | ':');
    unlinked
        .split_whitespace()
        .filter(|word| !word.chars().all(marks))
        .collect::<Vec<_>>()
        .join(" ")
        .replace('`', "")
        .replace("**", "")
}

/// A cleaned snippet without the note's title at its start: the opening of a
/// note holds its H1, which the row's label already shows. A snippet that is
/// only the title, or does not start with it, stays as it is.
fn without_title(snippet: String, title: &str) -> String {
    let title = title.replace('`', "");
    let title_words: Vec<&str> = title.split_whitespace().collect();
    let words: Vec<&str> = snippet.split_whitespace().collect();
    if title_words.is_empty()
        || words.len() <= title_words.len()
        || !words.starts_with(&title_words)
    {
        return snippet;
    }
    words[title_words.len()..].join(" ")
}

/// `text` with each `[[target]]` written as its target, and each
/// `[[target|alias]]` as its alias. A snippet may start inside a link: what
/// stands before a `]]` that nothing opened is the end of that link, and
/// reads as its alias, or as what is left of its target.
fn unlink(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    if let Some(end) = rest.find("]]")
        && !rest[..end].contains("[[")
    {
        let inner = &rest[..end];
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = &rest[end + 2..];
    }
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        let link = &rest[start + 2..];
        match link.find("]]") {
            Some(end) => {
                let inner = &link[..end];
                out.push_str(inner.rsplit('|').next().unwrap_or(inner));
                rest = &link[end + 2..];
            }
            None => {
                out.push_str(link);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// A heading over rows, or nothing when there are no rows.
fn section(doc: &mut Doc, title: &str, rows: Vec<Row>) {
    if !rows.is_empty() {
        doc.heading(title);
        doc.push(Block::Rows(rows));
    }
}

fn related(items: &Value) -> Vec<Row> {
    list(items)
        .into_iter()
        .take(40)
        .map(|item| {
            symbol_row(
                string(item, "qualified"),
                format!(
                    "{} {} in {}",
                    string(item, "relation"),
                    string(item, "qualified"),
                    string(item, "file")
                ),
            )
        })
        .collect()
}

/// One symbol: what it is, where it is, and what it touches.
pub fn symbol_page(detail: &Value) -> Doc {
    let symbol = &detail["symbol"];
    let mut doc = Doc::new(string(symbol, "name"));
    let mut body = vec![Block::Code {
        language: "rust".into(),
        text: string(symbol, "signature").to_string(),
    }];
    let comment = string(symbol, "doc");
    if !comment.is_empty() {
        body.push(Block::Text(vec![text(comment)]));
    }
    body.push(Block::Text(vec![
        file(string(symbol, "file")),
        text(format!(
            " — lines {} to {}",
            number(&symbol["start_line"]),
            number(&symbol["end_line"])
        )),
    ]));
    doc.push(Block::Card {
        title: string(symbol, "qualified").to_string(),
        chips: vec![
            (string(symbol, "kind").replace('_', " "), Tone::Tertiary),
            (string(symbol, "visibility").to_string(), Tone::Neutral),
        ],
        body,
    });
    let members = list(&detail["members"])
        .into_iter()
        .map(|member| symbol_row(string(member, "qualified"), string(member, "signature")))
        .collect();
    section(&mut doc, "Members", members);
    section(&mut doc, "Depends on", related(&detail["depends_on"]));
    section(&mut doc, "Used by", related(&detail["used_by"]));
    section(&mut doc, "Notes", note_rows(&detail["notes"]));
    doc
}

/// Search results, grouped by what was found.
pub fn search_page(query: &str, hits: &Value) -> Doc {
    let mut doc = Doc::new(format!("Search: {query}"));
    if list(hits).is_empty() {
        doc.push(Block::Empty("No results.".into()));
        return doc;
    }
    for (heading, targets) in hit_groups(hits) {
        let rows = targets
            .into_iter()
            .map(|target| {
                let row = Row::new(target.icon, target.label, target.action);
                let row = if target.code { row.code() } else { row };
                if target.detail.is_empty() {
                    row
                } else {
                    row.detail(target.detail)
                }
            })
            .collect();
        section(&mut doc, heading, rows);
    }
    doc
}

/// The hotspot ranking.
pub fn hotspots_page(rows: &Value) -> Doc {
    let rows = list(rows);
    let mut doc = Doc::new("Hotspots").lead(
        "Files that are both large and frequently changed. Defects concentrate here, and refactoring here pays off most.",
    );
    if rows.is_empty() {
        doc.push(Block::Empty(
            "No commit history is indexed yet. Commit your work, then press Sync.".into(),
        ));
        return doc;
    }
    let mut table = Table::new([
        Column::new("Score").weight(0.9),
        Column::new("File").weight(2.0),
        Column::numeric("Commits"),
        Column::numeric("Lines"),
        Column::new("Main author"),
        Column::numeric("Bus factor"),
    ]);
    for row in rows {
        let score = row["score"].as_f64().unwrap_or(0.0);
        table.row([
            Cell::Share {
                label: format!("{score:.1}"),
                share: score as f32 / 100.0,
                tone: Tone::Neutral,
            },
            file(string(row, "path")).into(),
            Cell::text(number(&row["commits"])),
            Cell::text(number(&row["lines"])),
            Cell::text(row["top_owner"].as_str().unwrap_or("—")),
            Cell::text(number(&row["bus_factor"])),
        ]);
    }
    doc.push(Block::Table(table));
    doc.text(
        "Bus factor is the smallest number of authors who together made over half of a file's commits. A value of 1 means one person holds the knowledge.",
    );
    doc
}

/// One file: risk, symbols, relations and notes.
pub fn file_page(context: &Value, risk: &Value, radius: &Value) -> Doc {
    let path = string(context, "path");
    let mut doc = Doc::new(path.rsplit('/').next().unwrap_or(path));
    let level = risk["level"].as_str().unwrap_or("unknown");
    let tone = match level {
        "high" => Tone::Error,
        "medium" => Tone::Warning,
        "low" => Tone::Success,
        _ => Tone::Neutral,
    };
    doc.push(Block::Stats(vec![
        Stat::new("Risk", level)
            .hint(format!("{} of 100", number(&risk["score"])))
            .tone(tone),
        Stat::new("Lines", number(&context["lines"])),
        Stat::new("Language", string(context, "language")),
    ]));
    doc.push(Block::Text(vec![code(path)]));
    let reasons: Vec<Line> = list(&risk["reasons"])
        .into_iter()
        .filter_map(Value::as_str)
        .map(rich)
        .collect();
    if !reasons.is_empty() {
        doc.heading("Risk");
        doc.push(Block::List {
            items: reasons,
            ordered: false,
        });
    }
    let owners = list(&risk["history"]["owners"]);
    if !owners.is_empty() {
        doc.heading("Ownership");
        let mut table = Table::new([
            Column::new("Author").weight(1.4),
            Column::numeric("Commits"),
            Column::new("Share"),
        ]);
        for owner in owners.into_iter().take(5) {
            let share = owner["share"].as_f64().unwrap_or(0.0);
            table.row([
                Cell::text(string(owner, "name")),
                Cell::text(number(&owner["commits"])),
                Cell::Share {
                    label: format!("{:.0}%", share * 100.0),
                    share: share as f32,
                    tone: Tone::Neutral,
                },
            ]);
        }
        doc.push(Block::Table(table));
    }
    let partners = list(&risk["history"]["partners"])
        .into_iter()
        .map(|partner| {
            file_row(string(partner, "path"))
                .detail(format!("together {} times", number(&partner["together"])))
        })
        .collect();
    section(&mut doc, "Usually changes with", partners);

    let files = |value: &Value| -> Vec<Row> {
        list(value)
            .into_iter()
            .filter_map(Value::as_str)
            .map(file_row)
            .collect()
    };
    let direct = files(&radius["direct"]);
    if !direct.is_empty() {
        doc.heading("Blast radius");
        doc.text("Direct dependents:");
        doc.push(Block::Rows(direct));
        let transitive = files(&radius["transitive"]);
        if !transitive.is_empty() {
            doc.text(format!(
                "Reached through further hops ({}):",
                transitive.len()
            ));
            doc.push(Block::Rows(transitive.into_iter().take(30).collect()));
        }
    }
    let symbols = list(&context["symbols"])
        .into_iter()
        .filter(|symbol| symbol["kind"] != "module")
        .take(60)
        .map(|symbol| symbol_row(string(symbol, "qualified"), string(symbol, "signature")))
        .collect();
    section(&mut doc, "Symbols", symbols);
    section(&mut doc, "Imports from", files(&context["imports"]));
    section(&mut doc, "Notes", note_rows(&context["notes"]));
    doc
}

/// The warning that opens the page of a proposal a reviewer agent held for
/// the person, with who held it and why.
fn push_held(doc: &mut Doc, proposal: &Value) {
    if let Some(held) = crate::review::held_in(proposal) {
        doc.push(Block::Alert {
            tone: Tone::Warning,
            text: held.text(),
            button: None,
        });
    }
}

/// One proposal for review.
pub fn proposal_page(detail: &Value) -> Doc {
    let proposal = &detail["proposal"];
    if proposal["kind"] == "retire" {
        return retire_page(proposal);
    }
    let mut doc = Doc::new("Proposed change");
    push_held(&mut doc, proposal);
    doc.push(Block::Text(vec![
        code(string(proposal, "note_path")),
        text(" — "),
        text(string(proposal, "reason")),
    ]));
    // Two things propose: a sync, when the code under the note changed, and
    // a coding agent that explained the note.
    let from_agent = proposal["kind"] == "agent";
    let pictures = detail["pictures"].as_array().map_or(0, Vec::len);
    let mut said = if from_agent {
        "A coding agent wrote an explanation for this note. You edited the note by hand, so the agent's text waits for your decision. Nothing is written until you approve.".to_string()
    } else {
        "This note was edited by hand, so the change waits for your decision. Nothing is written until you approve.".to_string()
    };
    match pictures {
        0 => {}
        1 => said.push_str(" Approving also gives the note 1 picture."),
        n => said.push_str(&format!(" Approving also gives the note {n} pictures.")),
    }
    doc.push(Block::Alert {
        tone: Tone::Info,
        text: said,
        button: None,
    });
    doc.push(Block::Code {
        language: "diff".into(),
        text: string(detail, "patch").trim_end().to_string(),
    });
    doc
}

/// Paths of a retired note's that the page names before it counts the rest.
const RETIRE_PATHS_SHOWN: usize = 3;

/// The first few of `names` as code, each between `before` and `after`.
fn push_some(line: &mut Line, names: &[&str], before: &str, after: &str) {
    for (index, name) in names.iter().take(RETIRE_PATHS_SHOWN).enumerate() {
        if index > 0 {
            line.push(text(", "));
        }
        line.push(code(format!("{before}{name}{after}")));
    }
}

/// A retire proposal: the notes their owner wrote that name only files that
/// are gone, or link only to notes that do not exist, each with the proof.
/// The check boxes that leave a note out stand above this page
/// (`review_view.rs`).
fn retire_page(proposal: &Value) -> Doc {
    let mut doc = Doc::new("Notes about code that is gone");
    push_held(&mut doc, proposal);
    doc.push(Block::Text(vec![text(string(proposal, "reason"))]));
    doc.push(Block::Alert {
        tone: Tone::Warning,
        text: "Each of these notes is about something that is no longer there: files or folders it names, or notes it links to that do not exist. Approving deletes the ticked notes from the wiki. Git keeps every one of them as it is now. A note you keep stays as history and is not proposed again.".into(),
        button: None,
    });
    let items: Vec<Line> = proposal["retire"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|note| {
            let gone: Vec<&str> = note["cited"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            // Folders that are gone, for paths git never held.
            let mut folders: Vec<&str> = note["inferred"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|found| found["folder"].as_str())
                .collect();
            folders.dedup();
            let links: Vec<&str> = note["links"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let mut line = vec![strong(string(note, "path")), text(" — ")];
            let mut first = true;
            if !gone.is_empty() {
                first = false;
                push_some(&mut line, &gone, "", "");
                line.push(text(match gone.len().saturating_sub(RETIRE_PATHS_SHOWN) {
                    0 if gone.len() == 1 => " is gone".to_string(),
                    0 => " are gone".to_string(),
                    more => format!(" and {more} more are gone"),
                }));
            }
            if !folders.is_empty() {
                if !first {
                    line.push(text("; "));
                }
                first = false;
                line.push(text(if folders.len() == 1 {
                    "the folder "
                } else {
                    "the folders "
                }));
                push_some(&mut line, &folders, "", "/");
                line.push(text(
                    match folders.len().saturating_sub(RETIRE_PATHS_SHOWN) {
                        0 if folders.len() == 1 => " is gone".to_string(),
                        0 => " are gone".to_string(),
                        more => format!(" and {more} more are gone"),
                    },
                ));
            }
            if !links.is_empty() {
                if !first {
                    line.push(text("; "));
                }
                line.push(text("every link leads to a note that does not exist: "));
                push_some(&mut line, &links, "[[", "]]");
                if links.len() > RETIRE_PATHS_SHOWN {
                    line.push(text(format!(
                        " and {} more",
                        links.len() - RETIRE_PATHS_SHOWN
                    )));
                }
            }
            line
        })
        .collect();
    doc.push(Block::List {
        items,
        ordered: false,
    });
    doc
}

/// The review page when no proposal waits.
pub fn review_empty_page() -> Doc {
    let mut doc = Doc::new("Review");
    doc.push(Block::Text(vec![strong("Nothing waits for review.")]));
    doc.push(Block::Alert {
        tone: Tone::Info,
        text: "A sync proposes a change to a note you edited by hand, and a coding agent proposes its explanation of such a note. Notes you wrote yourself, and notes a coding agent explained, are proposed for deletion when their code is gone. Each proposal waits here until you approve or reject it.".into(),
        button: None,
    });
    doc
}

/// What a sync did.
pub fn sync_page(report: &Value) -> Doc {
    let count = |key: &str| report[key].as_array().map(Vec::len).unwrap_or(0);
    let mut doc = Doc::new("Sync complete");
    doc.push(Block::Alert {
        tone: Tone::Success,
        text: format!(
            "{} notes written, {} unchanged.",
            count("written"),
            number(&report["kept"])
        ),
        button: None,
    });
    let first = vec![
        Stat::new("Written", count("written")),
        Stat::new("Unchanged", number(&report["kept"])),
        Stat::new("Queued for review", count("proposed")).tone(if count("proposed") > 0 {
            Tone::Warning
        } else {
            Tone::Neutral
        }),
    ];
    doc.push(Block::Stats(first));
    doc.push(Block::Stats(vec![
        Stat::new("Removed", count("removed")),
        Stat::new("Adopted", count("adopted")),
        Stat::new("Notes in all", number(&report["notes_total"])),
        Stat::new(
            "Links that resolve",
            format!(
                "{:.1}%",
                report["link_rate"].as_f64().unwrap_or(0.0) * 100.0
            ),
        ),
    ]));
    // CodeLore writes each note's facts; a coding agent explains it.
    let unexplained = report["unexplained"].as_u64().unwrap_or(0) as usize;
    let incomplete = report["incomplete"].as_u64().unwrap_or(0) as usize;
    let waiting = count("behind") + unexplained + incomplete;
    // Behind too, but their owner's: no agent's queue lists them.
    let edited = count("behind_edited");
    if waiting > 0 || count("merged") > 0 || edited > 0 {
        let mut stats = vec![
            Stat::new("Facts refreshed, explanation kept", count("merged")),
            Stat::new("Explanation may be behind", count("behind")).tone(if count("behind") > 0 {
                Tone::Warning
            } else {
                Tone::Neutral
            }),
            Stat::new("Not explained yet", unexplained),
        ];
        if incomplete > 0 {
            stats.push(Stat::new(
                "Without the section about their tests",
                incomplete,
            ));
        }
        if edited > 0 {
            stats.push(Stat::new("Behind, edited by hand", edited));
        }
        doc.push(Block::Stats(stats));
    }
    if waiting > 0 {
        doc.push(Block::Alert {
            tone: Tone::Info,
            text: format!(
                "{waiting} notes wait for a coding agent to explain them. In Claude Code with the CodeLore plugin, run {WRITE_NOTES}."
            ),
            button: None,
        });
    }
    // What became of notes whose subject is gone or moved, in the backend's
    // words; an older backend sends none.
    let gone: Vec<crate::doc::Line> = report["summary"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(crate::doc::rich)
        .collect();
    if !gone.is_empty() {
        doc.push(Block::Heading("Notes of code that is gone or moved".into()));
        doc.push(Block::List {
            items: gone,
            ordered: false,
        });
    }
    doc
}

/// How many notes wait for a coding agent, from the queue of
/// `GET /explanations?all=true`: those behind the code and those never
/// explained, and those that lack the section about their tests. 0 until the
/// queue has been read.
pub fn waiting_count(queue: Option<&Value>) -> u64 {
    queue.map_or(0, |queue| {
        let counts = &queue["waiting"];
        counts["behind"].as_u64().unwrap_or(0)
            + counts["unexplained"].as_u64().unwrap_or(0)
            + counts["incomplete"].as_u64().unwrap_or(0)
    })
}

/// The notes that wait for a coding agent to explain them, from the queue of
/// `GET /explanations?all=true`, in the backend's order: those behind the
/// code first. `None` while the queue is being read. `auto` says how many of
/// them agents explain by themselves at the start of a session, or `None`
/// while auto explaining is off.
pub fn waiting_page(queue: Option<&Value>, auto: Option<Count>) -> Doc {
    let mut doc = Doc::new("Waiting notes").lead(
        "These notes wait for a coding agent to explain what they are for and how they work.",
    );
    doc.push(Block::Alert {
        tone: Tone::Info,
        text: match auto {
            Some(Count::All) => "Auto explaining is on: coding agents with the CodeLore plugin \
                 explain all of these at the start of a session."
                .to_string(),
            Some(Count::Notes(n)) => format!(
                "Auto explaining is on: coding agents with the CodeLore plugin explain up to {n} \
                 of these at the start of a session. Run {WRITE_NOTES} to explain more."
            ),
            None => format!(
                "Auto explaining is off. Run {WRITE_NOTES} in Claude Code to explain these notes."
            ),
        },
        button: Some((
            "Settings".into(),
            Action::Settings(Some(Category::Repositories)),
        )),
    });
    let Some(queue) = queue else {
        doc.push(Block::Empty("Reading the waiting notes…".into()));
        return doc;
    };
    let counts = &queue["waiting"];
    let behind = counts["behind"].as_u64().unwrap_or(0);
    let incomplete = counts["incomplete"].as_u64().unwrap_or(0);
    let mut stats = vec![
        Stat::new("Behind the code", behind).tone(if behind > 0 {
            Tone::Warning
        } else {
            Tone::Neutral
        }),
        Stat::new(
            "Never explained",
            counts["unexplained"].as_u64().unwrap_or(0),
        ),
    ];
    // The backend leaves `incomplete` out when no note lacks that section.
    if incomplete > 0 {
        stats.push(Stat::new(
            "Without the section about their tests",
            incomplete,
        ));
    }
    // The backend leaves `claimed` out when no agent holds a note.
    stats.push(Stat::new(
        "Being written",
        queue["claimed"].as_u64().unwrap_or(0),
    ));
    doc.push(Block::Stats(stats));
    let rows: Vec<Row> = list(&queue["notes"])
        .into_iter()
        .filter_map(|note| {
            let path = note["path"].as_str()?;
            let title = note["title"]
                .as_str()
                .filter(|title| !title.is_empty())
                .unwrap_or(note_stem(path));
            let mut detail = match note["why"].as_str() {
                Some("behind") => "behind the code",
                Some("incomplete") => "lacks the section about its tests",
                _ => "never explained",
            }
            .to_string();
            if note["claimed"].as_bool().unwrap_or(false) {
                detail.push_str(" · an agent is writing it");
            }
            Some(Row::new(icons::NOTE, title, Action::Note(path.to_string())).detail(detail))
        })
        .collect();
    if rows.is_empty() {
        doc.push(Block::Empty("Every note is explained.".into()));
    } else {
        doc.push(Block::Rows(rows));
    }
    doc
}

/// The line above a note in the agent view: what the view is, and what it
/// leaves out of the note.
pub fn agent_view_line(left_out: &[String]) -> String {
    let start = "Agent view: the note as a coding agent reads it.";
    if left_out.is_empty() {
        format!("{start} The text is whole; the pictures are left out.")
    } else {
        format!(
            "{start} Left out: {}, which is a walk-through made by rule that the code shows, and the pictures.",
            left_out.join(", ")
        )
    }
}

/// What the details pane says about a note's explanation, a line for each
/// string: who wrote it, and why it may be behind. `explanation` is the
/// backend's word for where it stands. Nothing for a note no agent explains.
/// A note its owner `edited` waits in no agent's queue: what an agent wrote
/// for it would only be a proposal.
pub fn explanation_lines(
    explanation: &str,
    by: &str,
    behind: &[String],
    edited: bool,
) -> Vec<String> {
    let who = if by.is_empty() { "a coding agent" } else { by };
    match explanation {
        "waiting" if edited => {
            vec!["No coding agent is asked to explain it while it has your edit.".into()]
        }
        "waiting" => vec!["Facts written by rules. Waits for a coding agent to explain it.".into()],
        "explained" => vec![format!("Explained by {who}.")],
        "behind" => {
            let mut lines = vec![
                format!("Explained by {who}."),
                "The explanation may be behind the code:".to_string(),
            ];
            lines.extend(behind.iter().map(|reason| format!("• {reason}")));
            lines
        }
        _ => Vec::new(),
    }
}

/// A page that only says something, such as that there is no wiki yet.
pub fn message_page(message: &str) -> Doc {
    let mut doc = Doc::new("CodeLore");
    if !message.is_empty() {
        doc.push(Block::Text(vec![strong(message)]));
    }
    doc
}

/// The page shown when no backend could be reached: that the app keeps
/// looking for one, where its log is, and a button that tries again at once.
///
/// `remote` is the address of the backend saved in the settings, when that
/// is the one that did not answer. The app does not go back to a backend on
/// this machine by itself, which would show other wikis or none; the page
/// offers it.
pub fn offline_page(log: &str, logs: &str, remote: Option<&str>) -> Doc {
    let mut doc = message_page("The backend is not reachable.");
    doc.push(Block::Text(vec![text("CodeLore keeps trying to connect.")]));
    if let Some(remote) = remote {
        doc.push(Block::Text(vec![
            text("The backend at "),
            code(remote),
            text(", chosen in Settings, does not answer."),
        ]));
        doc.push(Block::Buttons(vec![
            Press::new("Use local backend", Action::UseLocalBackend),
            Press::new("Open settings", Action::Settings(Some(Category::Backend))),
        ]));
    }
    doc.push(Block::Setting {
        label: "Backend log".into(),
        value: log.into(),
        button: Some(("Try again".into(), Action::Reconnect)),
    });
    doc.push(Block::Setting {
        label: "Logs folder".into(),
        value: logs.into(),
        button: Some(("Open logs folder".into(), Action::OpenLogs)),
    });
    doc
}

#[cfg(test)]
mod tests;
