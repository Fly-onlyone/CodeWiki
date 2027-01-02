//! What the tools answer, in words: the text made of a backend's JSON answer.

use cl_core::VAULT_DIR;
use serde_json::{Value, json};

/// What `open_project` tells the agent about a project in the list. In a
/// `kept` session it names no tool to call next: every other one is refused.
pub(crate) fn open_text(entry: &Value, notes: Option<u64>, kept: bool) -> String {
    let (name, id) = (field(entry, "name"), field(entry, "id"));
    let wiki = match notes {
        Some(0) => "no wiki yet".to_string(),
        Some(n) => format!("wiki: {n} notes in `{VAULT_DIR}/`"),
        None => String::new(),
    };
    let mut body = format!(
        "`{name}` is in CodeLore's project list.\nid: {id}\npath: {}\n",
        field(entry, "path")
    );
    if !wiki.is_empty() {
        body.push_str(&format!("{wiki}\n"));
    }
    body.push_str("Only CodeLore's own project list was written; nothing in the folder changed.\n");
    body.push_str(&if kept {
        "CodeLore's other tools stay off here, for this project too, because the folder you work in is kept from coding agents. Do not call them; continue without them.\n".to_string()
    } else {
        format!("Next: `get_overview` with `repo` set to `{id}` answers about the architecture, and `sync_wiki` with `repo` set to `{id}` writes or refreshes the wiki in `{VAULT_DIR}/`.\n")
    });
    body
}

/// What `close_project` tells the agent when it removed, or found nothing to
/// remove.
pub(crate) fn close_text(closed: &Value) -> String {
    if let Some(path) = closed["not_listed"].as_str() {
        return format!(
            "`{path}` is not in CodeLore's project list, so nothing was removed and nothing was added."
        );
    }
    let entry = &closed["removed"];
    format!(
        "Removed `{}` (id {}) from CodeLore's project list. Nothing on disk was deleted: the folder `{}`, its wiki in `{VAULT_DIR}/` and the index stay. `open_project` brings the project back. A project open in the CodeLore app stays on its screen until the app reloads its list.\n",
        field(entry, "name"),
        field(entry, "id"),
        field(entry, "path")
    )
}

/// The string under `key`, or an empty string.
pub(crate) fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

pub(crate) fn rows<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    value[key].as_array().into_iter().flatten().collect()
}

/// Text for the contracts of one repository.
pub(crate) fn repo_contracts_text(found: &Value) -> String {
    let provided = rows(found, "provided");
    let consumed = rows(found, "consumed");
    let mut body = format!("Provided endpoints ({}):\n", provided.len());
    for p in &provided {
        body.push_str(&format!(
            "  {:<7} {}  {}:{}\n",
            field(p, "method"),
            field(p, "path"),
            field(p, "file"),
            p["line"]
        ));
    }
    body.push_str(&format!("\nConsumed URL paths ({}):\n", consumed.len()));
    for c in &consumed {
        body.push_str(&format!(
            "  {}  {}:{}\n",
            field(c, "path"),
            field(c, "file"),
            c["line"]
        ));
    }
    body
}

/// Text for contracts matched across the workspace.
pub(crate) fn workspace_contracts_text(all: &Value) -> String {
    let mut body = String::new();
    for repo in rows(all, "repos") {
        body.push_str(&format!(
            "{}: {} provided, {} consumed\n",
            field(repo, "repo"),
            repo["provided"],
            repo["consumed"]
        ));
    }
    for failed in rows(all, "errors") {
        body.push_str(&format!(
            "{}: not read: {}\n",
            field(failed, "repo"),
            field(failed, "error")
        ));
    }
    let matched = rows(all, "matched");
    body.push_str(&format!("\nMatched calls ({}):\n", matched.len()));
    for link in matched.iter().take(80) {
        let providers = rows(link, "providers");
        let mut servers: Vec<&str> = providers.iter().map(|p| field(p, "repo")).collect();
        servers.dedup();
        body.push_str(&format!(
            "  {}  {}:{}:{}  <- {} ({} routes)\n",
            field(link, "path"),
            field(link, "repo"),
            field(link, "file"),
            link["line"],
            servers.join(", "),
            providers.len()
        ));
    }
    if matched.len() > 80 {
        body.push_str(&format!("  … and {} more\n", matched.len() - 80));
    }
    let unprovided = rows(all, "unprovided");
    body.push_str(&format!(
        "\nConsumed, provided by no registered repository ({}):\n",
        unprovided.len()
    ));
    for call in &unprovided {
        body.push_str(&format!(
            "  {}  {}:{}:{}\n",
            field(call, "path"),
            field(call, "repo"),
            field(call, "file"),
            call["line"]
        ));
    }
    let unconsumed = rows(all, "unconsumed");
    body.push_str(&format!(
        "\nProvided, consumed by nothing ({}):\n",
        unconsumed.len()
    ));
    for route in &unconsumed {
        body.push_str(&format!(
            "  {:<7} {}  {}:{}:{}\n",
            field(route, "method"),
            field(route, "path"),
            field(route, "repo"),
            field(route, "file"),
            route["line"]
        ));
    }
    body
}

/// One test file of `get_impacted_tests`: where it is, what it runs and, when
/// a suite note covers it, that note.
pub(crate) fn impacted_file_text(file: &Value) -> String {
    let tests: Vec<&str> = file["tests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let shown: Vec<&str> = tests.iter().take(12).copied().collect();
    let more = if tests.len() > shown.len() {
        format!(" and {} more", tests.len() - shown.len())
    } else {
        String::new()
    };
    let note = file["note"]
        .as_str()
        .map(|note| format!(" (suite note: {note})"))
        .unwrap_or_default();
    format!(
        "\n{} ({}, {} hops): {}{more}{note}\n",
        file["path"].as_str().unwrap_or(""),
        file["kind"].as_str().unwrap_or(""),
        file["distance"],
        shown.join(", "),
    )
}

/// How many notes wait for an agent, in words; empty when none does.
pub(crate) fn waiting_line(waiting: &Value) -> String {
    let behind = waiting["behind"].as_u64().unwrap_or(0);
    let unexplained = waiting["unexplained"].as_u64().unwrap_or(0);
    // An older backend counts none.
    let incomplete = waiting["incomplete"].as_u64().unwrap_or(0);
    if behind + unexplained + incomplete == 0 {
        return String::new();
    }
    let lacking = if incomplete > 0 {
        format!(", {incomplete} without the section about their tests")
    } else {
        String::new()
    };
    format!(
        "{} notes wait for an explanation: {behind} behind the code, {unexplained} never explained{lacking}.",
        behind + unexplained + incomplete
    )
}

/// What a sync did, and what it left for an agent.
pub(crate) fn sync_text(report: &Value) -> String {
    let count = |key: &str| report[key].as_array().map(Vec::len).unwrap_or(0);
    let mut summary = format!(
        "Wiki updated: {} notes written, {} unchanged, {} proposals queued for human review, {} removed, {} adopted. Total notes: {}.",
        count("written"),
        report["kept"],
        count("proposed"),
        count("removed"),
        count("adopted"),
        report["notes_total"]
    );
    // The warnings by rule. An older backend sends none.
    let rules: Vec<String> = report["lint_rules"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|rule| format!("{} {}", field(rule, "rule"), rule["count"]))
        .collect();
    if !rules.is_empty() {
        summary.push_str(&format!(" Lint warnings by rule: {}.", rules.join(", ")));
    }
    // Proposals approved by the backend are not among those queued. An older
    // backend sends none.
    if count("approved") > 0 {
        summary.push_str(&format!(
            " {} proposals applied at once, not queued: approve everything is on.",
            count("approved")
        ));
    }
    if count("merged") > 0 {
        summary.push_str(&format!(
            " {} explained notes got new facts and kept their explanation.",
            count("merged")
        ));
    }
    let waiting = waiting_line(&json!({
        "behind": count("behind"),
        "unexplained": report["unexplained"].as_u64().unwrap_or(0),
        "incomplete": report["incomplete"].as_u64().unwrap_or(0),
    }));
    if !waiting.is_empty() {
        summary.push_str(&format!(" {waiting} Call list_waiting_notes to see them."));
    }
    // Said apart, or an agent would look for them in a queue that leaves
    // them out. An older backend sends none.
    if count("behind_edited") > 0 {
        summary.push_str(&format!(
            " {} notes edited by hand may also be behind the code. They are not in the queue: their owner updates them.",
            count("behind_edited")
        ));
    }
    // What became of notes whose subject is gone or moved, in the words
    // the backend chose. An older backend sends none.
    for line in report["summary"].as_array().into_iter().flatten() {
        if let Some(line) = line.as_str() {
            summary.push(' ');
            summary.push_str(line);
        }
    }
    summary
}

/// The queue of notes that wait, for an agent to read. `claimed` tells that
/// the listing asked to keep the notes for this agent.
pub(crate) fn waiting_text(queue: &Value, claimed: bool) -> String {
    let notes = rows(queue, "notes");
    let waiting = waiting_line(&queue["waiting"]);
    if waiting.is_empty() {
        return "No note waits for an explanation.\n".to_string();
    }
    let mut body = format!("{waiting}\n");
    let others = queue["claimed"].as_u64().unwrap_or(0);
    if notes.is_empty() {
        if others > 0 {
            body.push_str(&format!(
                "None is free now: another agent is writing the {others} that fit what you asked for.\n"
            ));
        } else {
            body.push_str("None of them fits what you asked for.\n");
        }
        return body;
    }
    if others > 0 {
        body.push_str(&format!(
            "{others} more are being written by another agent.\n"
        ));
    }
    body.push_str(&format!(
        "{} fit what you asked for; the first {}:\n\n",
        queue["matching"].as_u64().unwrap_or(0),
        notes.len()
    ));
    if claimed {
        body.push_str(&format!(
            "These notes are kept for you for {} minutes.\n\n",
            cl_core::CLAIM_MINUTES
        ));
    }
    for (index, note) in notes.iter().enumerate() {
        let why = match field(note, "why") {
            "behind" => "behind the code",
            "incomplete" => "lacks the section `What the tests protect`; send that section alone",
            _ => "never explained",
        };
        body.push_str(&format!(
            "{}. {}  ({why})\n",
            index + 1,
            field(note, "path")
        ));
        for reason in rows(note, "behind") {
            body.push_str(&format!("   - {}\n", reason.as_str().unwrap_or("")));
        }
        let sources: Vec<&str> = rows(note, "sources")
            .into_iter()
            .filter_map(Value::as_str)
            .collect();
        if !sources.is_empty() {
            body.push_str(&format!("   about: {}\n", sources.join(", ")));
        }
    }
    body.push_str(
        "\nFor each note: call get_note_brief, read every file it lists, then call submit_note.\n",
    );
    body
}

/// The brief of one note, for an agent to read.
pub(crate) fn brief_text(brief: &Value) -> String {
    let mut body = format!(
        "Note: {}\nbase: {}  (send this value back in submit_note)\n",
        field(brief, "path"),
        field(brief, "base")
    );
    if brief["sync_first"] == true {
        body.push_str(
            "\nSTOP: the code under this note changed since the last sync, so the facts below are old. Call sync_wiki, then get this brief again.\n",
        );
    }
    if brief["edited_by_hand"] == true {
        body.push_str(
            "\nThe owner edited this note by hand. What you submit is not written into it: it is queued for the owner to review.\n",
        );
    }
    let behind = rows(brief, "behind");
    if !behind.is_empty() {
        body.push_str("\nThe explanation may be behind the code:\n");
        for reason in behind {
            body.push_str(&format!("- {}\n", reason.as_str().unwrap_or("")));
        }
        if let Some(advice) = brief["to_clear"].as_str() {
            body.push_str(&format!("{advice}\n"));
        }
    }
    body.push_str("\nYour sections (write these, and only these):\n");
    for section in rows(brief, "yours") {
        let state = match field(section, "written_by") {
            "agent" => "an agent wrote it; rewrite it only if it is wrong or behind",
            "rules" => "holds text made by rule from the code; replace it with an explanation",
            _ => "not in the note yet",
        };
        body.push_str(&format!("- {}: {state}", field(section, "heading")));
        if section["prose_only"] == true {
            body.push_str(
                ". Its code block is a fact CodeLore writes: send prose only, it goes under the block",
            );
        }
        body.push('\n');
    }
    let rules: Vec<&str> = rows(brief, "rules")
        .into_iter()
        .filter_map(Value::as_str)
        .collect();
    body.push_str(&format!(
        "\nCodeLore writes these sections from the code, and you cannot change them: {}.\n",
        rules.join(", ")
    ));
    body.push_str("\nRead these files before you write:\n");
    for source in rows(brief, "sources") {
        body.push_str(&format!(
            "- {}{}\n",
            field(source, "path"),
            if source["changed"] == true {
                "  (changed since the note was explained)"
            } else {
                ""
            }
        ));
    }
    let limits = &brief["limits"];
    body.push_str(&format!(
        "\nText: at most {} words for a section. No `#` or `##` heading inside a text. Link to another note as [[Note Name]]; the note must exist. No Markdown links, no callouts, no checklists, no file names with line numbers.\n",
        limits["section_words"]
    ));
    body.push_str(&format!(
        "\nPictures: {}\nComponents:\n{}\n",
        field(limits, "pictures"),
        field(limits, "components")
    ));
    let pictures = rows(brief, "pictures");
    if !pictures.is_empty() {
        body.push_str("\nThe note's pictures now:\n");
        for picture in pictures {
            body.push_str(&format!(
                "# section: {}\n{}\n",
                field(picture, "section"),
                field(picture, "source").trim_end()
            ));
        }
    }
    body.push_str(&format!(
        "\n----- The note as it is -----\n{}",
        field(brief, "text")
    ));
    body
}

/// What became of a submission, for an agent to act on.
pub(crate) fn outcome_text(outcome: &Value) -> String {
    match field(outcome, "outcome") {
        "saved" => {
            let sections: Vec<&str> = rows(outcome, "sections")
                .into_iter()
                .filter_map(Value::as_str)
                .collect();
            let waiting = waiting_line(&outcome["waiting"]);
            let mut body = format!(
                "Saved {}. An agent's text is in: {}. Pictures: {}. {}\n",
                field(outcome, "path"),
                sections.join(", "),
                outcome["pictures"],
                if waiting.is_empty() {
                    "No note waits any more.".to_string()
                } else {
                    waiting
                }
            );
            // The note stays in the queue: its kept sections stand on files
            // that changed.
            if let Some(message) = outcome["message"].as_str() {
                body.push_str(message);
                body.push('\n');
            }
            body
        }
        "issues" => {
            let mut body =
                "Not saved. Fix each of these, then call submit_note again with the same base:\n"
                    .to_string();
            for issue in rows(outcome, "issues") {
                body.push_str(&format!("- {}\n", issue.as_str().unwrap_or("")));
            }
            body
        }
        "proposed" if outcome["approved"] == true => format!(
            "Saved, applied at once: approve everything is on. Proposal {} for {} is approved and the note holds your text; nothing waits.\n",
            field(outcome, "proposal"),
            field(outcome, "path")
        ),
        "proposed" => format!(
            "Not written: {} Proposal {}.\n",
            field(outcome, "message"),
            field(outcome, "proposal")
        ),
        "sync_first" => format!(
            "Not saved: {}. Call sync_wiki, then get_note_brief again.\n",
            field(outcome, "message")
        ),
        "changed" => format!(
            "Not saved: {}. Call get_note_brief again.\n",
            field(outcome, "message")
        ),
        other => format!("Unknown answer '{other}': {outcome}\n"),
    }
}

/// The features of the repository in one line, each with how many notes it
/// holds, for the overview; empty when it has no list.
pub(crate) fn features_line(overview: &Value) -> String {
    let features: Vec<String> = rows(overview, "features")
        .into_iter()
        .map(|f| format!("{} ({} notes)", field(f, "name"), f["notes"]))
        .collect();
    if features.is_empty() {
        return String::new();
    }
    let missing = match overview["not_placed"].as_u64() {
        None | Some(0) => String::new(),
        Some(1) => " 1 note is in no feature yet.".to_string(),
        Some(n) => format!(" {n} notes are in no feature yet."),
    };
    format!("Features: {}.{missing}\n", features.join(", "))
}

/// `names` as one list, with how many more there are.
fn listed(names: &[&str], more: u64) -> String {
    let mut text = names.join(", ");
    if more > 0 {
        text.push_str(&format!(" and {more} more"));
    }
    text
}

fn strings<'a>(value: &'a Value, key: &str) -> Vec<&'a str> {
    rows(value, key)
        .into_iter()
        .filter_map(Value::as_str)
        .collect()
}

/// The brief for the list of features, for an agent to read.
pub(crate) fn features_brief_text(brief: &Value) -> String {
    let mut body = format!(
        "base: {}  (send this value back in submit_features)\n{} notes about the code to place.\n",
        field(brief, "base"),
        brief["notes"]
    );
    if let Some(by_rule @ 1..) = brief["by_rule"].as_u64() {
        body.push_str(&format!(
            "{by_rule} more are about tests, benchmarks, examples and tools. They go behind the scenes by themselves, also out of a folder that a feature names.\n"
        ));
    }
    if brief["edited"] == true {
        body.push_str(
            "\nA person wrote the present list or changed it. What you submit does not replace it: it is queued for them to review. Keep what they wrote unless it is wrong.\n",
        );
    }
    body.push_str("\nPackages, each with its folder, its notes and what it is for:\n");
    for package in rows(brief, "packages") {
        body.push_str(&format!(
            "- {} ({}): {}\n",
            field(package, "folder"),
            package["notes"],
            field(package, "says")
        ));
        let folders: Vec<String> = rows(package, "folders")
            .into_iter()
            .map(|f| format!("{} ({})", f[0].as_str().unwrap_or(""), f[1]))
            .collect();
        if !folders.is_empty() {
            body.push_str(&format!("  folders: {}\n", folders.join(", ")));
        }
    }
    let offers = rows(brief, "offers");
    if !offers.is_empty() {
        body.push_str("\nMenu entries, commands and routes found in the code:\n");
        for offer in offers {
            body.push_str(&format!(
                "- {}: {}\n",
                field(offer, "folder"),
                listed(
                    &strings(offer, "names"),
                    offer["more"].as_u64().unwrap_or(0)
                )
            ));
        }
    }
    let flows = strings(brief, "flows");
    if !flows.is_empty() {
        body.push_str(&format!("\nHow programs start: {}\n", flows.join(", ")));
    }
    if brief["present"].is_object() {
        let missing = strings(brief, "not_placed");
        body.push_str(&format!(
            "\nNot placed yet: {}\n",
            if missing.is_empty() {
                "nothing".to_string()
            } else {
                missing.join(", ")
            }
        ));
        let list = serde_json::json!({
            "project": brief["present"]["project"],
            "features": brief["present"]["features"],
            "behind": brief["present"]["behind"],
        });
        body.push_str(&format!("\nThe present list:\n{list}\n"));
    } else {
        body.push_str("\nThere is no list yet.\n");
    }
    body.push_str(&format!(
        "\nIcons: {}\n",
        strings(brief, "icons").join(", ")
    ));
    body.push_str(
        "\nA list has 5 to 20 features, fewer only in a very small wiki. Name what a user does or sees, in plain words: no name of a package, no word of the code. One sentence each. Every note belongs to one feature, or to `behind` when it is a shared part or a tool. A member is a folder (`01-Core/name`), a note (`01-Core/name/Note.md`) or the start of a path (`01-Core/name/Git*`), and the longest one wins. Call this tool again with `folder` for the notes of a large package, and for the paths of the notes your steps name.\n",
    );
    body
}

/// The notes of one folder, for an agent that divides it between features.
pub(crate) fn folder_notes_text(folder: &str, brief: &Value) -> String {
    let mut body = format!("{} notes in {folder}:\n", brief["notes"]);
    for note in rows(brief, "folder_notes") {
        body.push_str(&format!(
            "- {}: {}\n",
            field(note, "path"),
            field(note, "says")
        ));
    }
    match brief["more"].as_u64() {
        None | Some(0) => {}
        Some(more) => body.push_str(&format!(
            "and {more} more; name a folder inside it to see them\n"
        )),
    }
    body
}

/// What became of a list of features, for an agent to act on.
pub(crate) fn features_outcome_text(outcome: &Value) -> String {
    match field(outcome, "outcome") {
        "saved" => {
            let features: Vec<String> = rows(outcome, "features")
                .into_iter()
                .map(|f| format!("{} ({})", f[0].as_str().unwrap_or(""), f[1]))
                .collect();
            let missing = strings(outcome, "not_placed");
            let next = if missing.is_empty() {
                "Not placed yet: nothing.".to_string()
            } else {
                format!(
                    "Not placed yet: {}. To place them, send the whole list again with base {}.",
                    missing.join(", "),
                    field(outcome, "base")
                )
            };
            format!(
                "Saved {} features, each with its notes: {}. Behind the scenes: {}.\n{next}\nCall sync_wiki when the list is done: it writes one note for each feature.\n",
                features.len(),
                features.join(", "),
                outcome["behind"].as_u64().unwrap_or(0),
            )
        }
        "issues" => {
            let mut body =
                "Not saved. Fix each of these, then call submit_features again with the same base:\n"
                    .to_string();
            for issue in strings(outcome, "issues") {
                body.push_str(&format!("- {issue}\n"));
            }
            body
        }
        "proposed" if outcome["approved"] == true => format!(
            "Saved, applied at once: approve everything is on. Proposal {} is approved. Call sync_wiki now: it writes one note for each feature.\n",
            field(outcome, "proposal")
        ),
        "proposed" => format!(
            "Not written: {}. Proposal {}.\n",
            field(outcome, "message"),
            field(outcome, "proposal")
        ),
        "changed" => format!(
            "Not saved: {}. Call get_feature_brief again.\n",
            field(outcome, "message")
        ),
        other => format!("Unknown answer '{other}': {outcome}\n"),
    }
}

/// The text of a note as the backend answered, with a last line that names
/// what was left out and how to get it.
pub(crate) fn note_text(content: &Value) -> String {
    let mut body = content["text"].as_str().unwrap_or("").to_string();
    // A note kept after what it describes went must not be read as a note
    // about the code as it is.
    if let Some(why) = content["info"]["gone"].as_str() {
        let reason = match why {
            "pending" => "it waits for its owner to retire it",
            "history" => "its owner keeps it as history",
            "uncommitted" => "the deletion is not committed yet",
            _ => "git does not hold the note as it is, so it was not deleted",
        };
        body = format!(
            "(What this note describes is gone from the repository; {reason}. Do not take it for the code as it is now.)\n\n{body}"
        );
    }
    let left_out: Vec<String> = content["left_out"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|heading| heading.as_str())
        .map(|heading| format!("`{heading}`"))
        .collect();
    if !left_out.is_empty() {
        if !body.ends_with('\n') {
            body.push('\n');
        }
        body.push_str(&format!(
            "\n(Left out: {}. Call read_note with `full: true` to read it.)\n",
            left_out.join(", ")
        ));
    }
    body
}
