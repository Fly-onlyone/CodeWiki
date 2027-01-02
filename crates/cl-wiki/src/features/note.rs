//! The notes about the features, which rules write from the list, so that
//! Obsidian and a reader on GitHub have them too.

use std::path::Path;

use cl_core::Error;
use cl_vault::features::{FEATURES_FOLDER, Feature, Features};
use cl_vault::{NoteKind, Registry, VaultMeta, sanitize_name};

use super::{Placement, folder, names};
use crate::generate::Report;
use crate::plan::{Planned, Subject};
use crate::render::front;
use crate::zones::ZONE_CORE;

/// The notes to plan for the features of `list`, in its order. Two whose
/// names give one file name are one note: the first.
pub(crate) fn planned(list: &Features) -> Vec<Planned> {
    let mut notes: Vec<Planned> = Vec::new();
    for feature in &list.features {
        let title = sanitize_name(&clean(&feature.name));
        let id = format!("feature:{}", title.to_lowercase());
        if title.is_empty() || notes.iter().any(|note| note.id == id) {
            continue;
        }
        notes.push(Planned {
            id,
            dir: FEATURES_FOLDER.to_string(),
            title,
            // A map: it names notes and states no fact of its own. An older
            // CodeLore knows the kind, and can read the vault.
            kind: NoteKind::Index,
            tags: vec!["moc".into(), "feature".into()],
            subject: Subject::Feature(Box::new(feature.clone())),
            sources: Vec::new(),
        });
    }
    notes
}

/// `text` as one line of plain words. The list may be edited by hand, and a
/// bracket or a line break in it must not fail the sync of every note.
pub(crate) fn clean(text: &str) -> String {
    let plain: String = text
        .chars()
        .map(|c| match c {
            '[' | ']' | '`' | '<' | '>' | '#' | '|' | '*' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The link to the note at the vault path `path`, when there will be one
/// after the run: `known` says so of a note's id.
fn link(path: &str, registry: &Registry, known: &dyn Fn(&str) -> bool) -> Option<String> {
    let target = path.strip_suffix(".md").unwrap_or(path);
    let entry = registry.resolve(target, "")?;
    if !target.contains('/') || !known(&entry.id) {
        return None;
    }
    Some(match entry.kind {
        NoteKind::Index => {
            let named = target.strip_suffix("/_index").unwrap_or(target);
            let label = [ZONE_CORE, FEATURES_FOLDER]
                .iter()
                .find_map(|zone| named.strip_prefix(zone))
                .unwrap_or(named);
            format!("[[{target}|{}]]", label.trim_start_matches('/'))
        }
        _ => format!("[[{}]]", super::stem(path)),
    })
}

/// The maps of the folders that `members` name, as links.
fn folders(members: &[String], registry: &Registry, known: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut links: Vec<String> = Vec::new();
    for rule in members {
        let found = if rule.ends_with(".md") {
            link(rule, registry, known)
        } else {
            let dir = if rule.ends_with('*') {
                folder(rule)
            } else {
                rule.as_str()
            };
            link(&format!("{dir}/_index.md"), registry, known)
        };
        if let Some(found) = found.filter(|found| !links.contains(found)) {
            links.push(found);
        }
    }
    links
}

/// The text of the note about `feature`.
pub(crate) fn render(
    note: &Planned,
    feature: &Feature,
    registry: &Registry,
    known: &dyn Fn(&str) -> bool,
) -> String {
    let link = |path: &str| link(path, registry, known);
    let says = clean(&feature.says);
    let says = if says.is_empty() {
        "One thing the software does."
    } else {
        says.as_str()
    };
    let mut out = front(&note.tags);
    out.push_str(&format!("# {}\n\n> {says}\n", note.title));
    let mut section = |heading: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            out.push_str(&format!("\n## {heading}\n\n{}\n", lines.join("\n")));
        }
    };
    if let Some(steps) = &feature.steps {
        let title = clean(&steps.title);
        let lines = steps
            .list
            .iter()
            .filter(|step| !clean(&step.does).is_empty())
            .enumerate()
            .map(|(at, step)| {
                let mut line = format!("{}. {}", at + 1, clean(&step.does));
                let says = clean(&step.says);
                match (link(&step.note), says.is_empty()) {
                    (Some(link), true) => line.push_str(&format!(" {link}")),
                    (Some(link), false) => line.push_str(&format!(" {link}: {says}")),
                    (None, false) => line.push_str(&format!(" {says}")),
                    (None, true) => {}
                }
                line
            })
            .collect();
        section(
            if title.is_empty() {
                "How it happens"
            } else {
                title.as_str()
            },
            lines,
        );
    }
    section(
        "Its parts",
        feature
            .parts
            .iter()
            .map(|part| {
                let places = folders(&part.members, registry, known);
                let places = match places.is_empty() {
                    true => String::new(),
                    false => format!(" In {}.", places.join(", ")),
                };
                format!("- **{}**: {}{places}", clean(&part.name), clean(&part.says))
            })
            .collect(),
    );
    section(
        "Where in the code",
        folders(&feature.members, registry, known)
            .iter()
            .map(|link| format!("- {link}"))
            .collect(),
    );
    section(
        "Close to it",
        feature
            .close
            .iter()
            .filter_map(|name| link(&super::note_path(&clean(name))))
            .map(|link| format!("- {link}"))
            .collect(),
    );
    section("See also", vec!["- [[_HOME]]".to_string()]);
    out
}

/// Let the rules of `list` follow notes that moved in this run, each from
/// one vault path to another, which `meta` knows already: a rule that names one note, and a rule that
/// names a folder out of which every note went to one other folder. Returns
/// whether anything changed. A list that a person edited follows too, and
/// stays theirs.
pub(crate) fn follow(list: &mut Features, renames: &[(String, String)], meta: &VaultMeta) -> bool {
    if renames.is_empty() {
        return false;
    }
    let edited = list.edited();
    let mut changed = false;
    // The map of a folder is no note that stays: it goes with the folder.
    let holds_more = |rule: &str| {
        meta.notes
            .values()
            .any(|entry| entry.kind != NoteKind::Index && names(rule, &entry.path))
    };
    let moved = |path: &str| renames.iter().find(|(from, _)| from == path);
    for rule in list.members_mut() {
        let to = if rule.ends_with(".md") {
            moved(rule.as_str()).map(|(_, to)| to.clone())
        } else if rule.ends_with('*') || holds_more(rule.as_str()) {
            None
        } else {
            folder_moved(rule.as_str(), renames)
        };
        if let Some(to) = to {
            *rule = to;
            changed = true;
        }
    }
    for feature in &mut list.features {
        let steps = feature.steps.iter_mut().flat_map(|s| s.list.iter_mut());
        for step in steps {
            if let Some((_, to)) = moved(step.note.as_str()) {
                step.note = to.clone();
                changed = true;
            }
        }
    }
    if changed && !edited {
        list.mark_written();
    }
    changed
}

/// The folder that holds what was in `rule`, when all that moved out of it
/// went to the same one and kept its place there.
fn folder_moved(rule: &str, renames: &[(String, String)]) -> Option<String> {
    let mut found: Option<&str> = None;
    for (from, to) in renames.iter().filter(|(from, _)| names(rule, from)) {
        let rest = &from[rule.len()..];
        let base = to.strip_suffix(rest).or_else(|| {
            // The note about a package is called as its folder is.
            (folder(from) == rule).then(|| folder(to))
        })?;
        if found.is_some_and(|found| found != base) {
            return None;
        }
        found = Some(base);
    }
    found
        .filter(|base| *base != rule && !base.is_empty())
        .map(str::to_string)
}

/// Say in the report of a run which features hold no note any more, and how
/// many notes about the code are in none.
pub(crate) fn report(list: &Features, meta: &VaultMeta, vault: &Path, report: &mut Report) {
    let placement = Placement::of(list, meta, vault);
    report.empty_features = list
        .features
        .iter()
        .enumerate()
        .filter(|(at, _)| placement.count(*at) == 0)
        .map(|(_, feature)| feature.name.clone())
        .collect();
    report.not_placed = placement.not_placed;
}

/// Whether the note `id` is one about a feature.
pub(crate) fn is_feature(id: &str) -> bool {
    id.starts_with("feature:")
}

/// The list for a run that moved the notes in `renames`, with the rules that
/// followed them; whether it has to be saved; and why it cannot be read, when
/// it cannot. The run goes on without it then: a slip in a file edited by
/// hand must not stop the wiki.
pub(crate) fn for_run(
    vault: &Path,
    renames: &[(String, String)],
    meta: &VaultMeta,
) -> (Option<Features>, bool, Option<Error>) {
    match Features::load(vault) {
        Ok(Some(mut list)) => {
            let changed = follow(&mut list, renames, meta);
            (Some(list), changed, None)
        }
        Ok(None) => (None, false, None),
        Err(e) => (None, false, Some(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cl_vault::features::{Part, Step, Steps};

    fn list(members: &[&str]) -> Features {
        let mut list = Features {
            features: vec![Feature {
                name: "Git".into(),
                says: "Commits.".into(),
                members: members.iter().map(|m| m.to_string()).collect(),
                parts: vec![Part::default()],
                steps: Some(Steps {
                    title: "How".into(),
                    list: vec![Step {
                        does: "You commit.".into(),
                        note: "01-Core/vcs/Panel.md".into(),
                        says: String::new(),
                    }],
                }),
                ..Feature::default()
            }],
            ..Features::default()
        };
        list.mark_written();
        list
    }

    fn renames(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(from, to)| (from.to_string(), to.to_string()))
            .collect()
    }

    #[test]
    fn a_rule_follows_a_folder_and_a_note_that_moved() {
        let mut list = list(&["01-Core/vcs", "01-Core/vcs/Panel.md", "01-Core/vcs/Pan*"]);
        let moved = renames(&[
            ("01-Core/vcs/vcs.md", "01-Core/git/git.md"),
            ("01-Core/vcs/Panel.md", "01-Core/git/Panel.md"),
            ("01-Core/vcs/a/Log.md", "01-Core/git/a/Log.md"),
        ]);
        assert!(follow(&mut list, &moved, &VaultMeta::default()));
        let feature = &list.features[0];
        assert_eq!(
            feature.members,
            ["01-Core/git", "01-Core/git/Panel.md", "01-Core/vcs/Pan*"]
        );
        let steps = feature.steps.as_ref().unwrap();
        assert_eq!(steps.list[0].note, "01-Core/git/Panel.md");
        assert!(!list.edited(), "no person did this");
        assert!(!follow(&mut list, &[], &VaultMeta::default()));
    }

    #[test]
    fn a_folder_whose_notes_went_two_ways_keeps_its_rule() {
        let mut list = list(&["01-Core/vcs"]);
        let moved = renames(&[
            ("01-Core/vcs/A.md", "01-Core/git/A.md"),
            ("01-Core/vcs/B.md", "01-Core/log/B.md"),
        ]);
        follow(&mut list, &moved, &VaultMeta::default());
        assert_eq!(list.features[0].members, ["01-Core/vcs"]);
    }

    #[test]
    fn a_name_edited_by_hand_cannot_break_a_note() {
        assert_eq!(clean("a [[b]]\n`c` | <d> #e"), "a b c d e");
    }
}
