//! The notes about the features, which rules write from the list, so that
//! Obsidian and a reader on GitHub have them too.

use std::collections::HashSet;
use std::path::Path;

use cl_core::Error;
use cl_vault::features::{FEATURES_FOLDER, Feature, Features};
use cl_vault::{NoteKind, Registry, VaultMeta};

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
        let title = super::title(&feature.name);
        let id = super::id_of(&feature.name);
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
            let label = named.strip_prefix(ZONE_CORE).unwrap_or(named);
            let label = label.strip_prefix(FEATURES_FOLDER).unwrap_or(label);
            let label = label.strip_suffix(super::SUFFIX).unwrap_or(label);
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
            .filter_map(|name| link(&super::note_path(name)))
            .map(|link| format!("- {link}"))
            .collect(),
    );
    section("See also", vec!["- [[_HOME]]".to_string()]);
    out
}

/// Let the rules of `list` follow notes that moved in this run, each from
/// one vault path to another, which `meta` knows already: a rule that names
/// one note, and a rule that names a folder out of which every note went to
/// one other folder. Where the rule of another feature names that place
/// already, the notes are named one by one, or this feature would lose them.
/// Returns whether anything changed. A list that a person edited follows too,
/// and stays theirs.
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
    let mut taken: HashSet<String> = list.members().cloned().collect();
    for members in list.members_mut() {
        let mut next: Vec<String> = Vec::with_capacity(members.len());
        for rule in members.drain(..) {
            let to = if rule.ends_with(".md") {
                moved(&rule).map(|(_, to)| to.clone())
            } else if rule.ends_with('*') || holds_more(&rule) {
                None
            } else {
                folder_moved(&rule, renames)
            };
            let Some(to) = to else {
                next.push(rule);
                continue;
            };
            changed = true;
            if taken.insert(to.clone()) {
                next.push(to);
            } else if !rule.ends_with(".md") {
                let notes = renames.iter().filter(|(from, _)| names(&rule, from));
                let notes = notes.filter(|(_, to)| to.ends_with(".md"));
                next.extend(
                    notes
                        .filter(|(_, to)| taken.insert(to.clone()))
                        .map(|(_, to)| to.clone()),
                );
            }
        }
        *members = next;
    }
    for feature in &mut list.features {
        let steps = feature.steps.iter_mut().flat_map(|s| s.list.iter_mut());
        for step in steps {
            if let Some((_, to)) = moved(&step.note) {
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

/// Let the notes about the features follow a new name, with what a person
/// wrote in them: one whose feature an agent renamed ([`Feature::was`]), and
/// one whose name is only set in other letters. Returns the files to move.
/// A file that is in the way is somebody's, and then nothing moves.
pub(crate) fn carry(
    vault: &Path,
    list: &Features,
    notes: &[Planned],
    meta: &mut VaultMeta,
) -> Vec<(String, String)> {
    let mut moves = Vec::new();
    for feature in &list.features {
        let (id, to) = (super::id_of(&feature.name), super::note_path(&feature.name));
        let old = match &feature.was {
            _ if meta.notes.contains_key(&id) => id.clone(),
            Some(was) => super::id_of(was),
            None => continue,
        };
        let kept = old != id && notes.iter().any(|note| note.id == old);
        let Some(from) = meta.notes.get(&old).map(|entry| entry.path.clone()) else {
            continue;
        };
        let in_the_way = !from.eq_ignore_ascii_case(&to) && vault.join(&to).exists();
        if kept || from == to || in_the_way {
            continue;
        }
        if let Some(mut entry) = meta.notes.remove(&old) {
            entry.id = id.clone();
            entry.path = to.clone();
            entry.gone = None;
            meta.notes.insert(id, entry);
            moves.push((from, to));
        }
    }
    moves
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

/// How the id of a note about a feature starts.
pub(super) const ID: &str = "feature:";

/// Whether the note `id` is one about a feature.
pub(crate) fn is_feature(id: &str) -> bool {
    id.starts_with(ID)
}

/// The heading of the features in the home note.
pub(crate) const HOME_HEADING: &str = "## ✨ What it does";

/// The features of the home note as it is on disk, heading and all: what it
/// goes on saying while the list cannot be read.
pub(crate) fn home_section(vault: &Path) -> Option<String> {
    let home = std::fs::read_to_string(vault.join("_HOME.md")).ok()?;
    let home = home.replace("\r\n", "\n");
    let section = &home[home.find(HOME_HEADING)?..];
    let end = section[2..]
        .find("\n## ")
        .map_or(section.len(), |at| at + 2);
    Some(section[..end].trim_end().to_string())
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

    /// A vault with a note at each of `paths`.
    fn vault(paths: &[&str]) -> VaultMeta {
        let mut meta = VaultMeta::default();
        for path in paths {
            let entry: cl_vault::NoteEntry = serde_json::from_value(serde_json::json!({
                "id": format!("type:{path}"), "path": path, "kind": "concept",
                "origin": "generated", "body_hash": "", "input_hash": "",
            }))
            .unwrap();
            meta.notes.insert(entry.id.clone(), entry);
        }
        meta
    }

    #[test]
    fn a_folder_that_still_holds_notes_keeps_its_rule() {
        let moved = renames(&[("01-Core/vcs/Panel.md", "01-Core/ui/Panel.md")]);
        let meta = vault(&["01-Core/ui/Panel.md", "01-Core/vcs/Log.md"]);
        let mut list = list(&["01-Core/vcs"]);
        follow(&mut list, &moved, &meta);
        assert_eq!(list.features[0].members, ["01-Core/vcs"]);
        // The step goes to where its note is now.
        let steps = list.features[0].steps.as_ref().unwrap();
        assert_eq!(steps.list[0].note, "01-Core/ui/Panel.md");
    }

    #[test]
    fn a_folder_that_moves_into_that_of_another_feature_keeps_its_notes() {
        let mut list = list(&["01-Core/vcs"]);
        list.features.push(Feature {
            name: "The Window".into(),
            says: "What you see.".into(),
            members: vec!["01-Core/ui".into()],
            ..Feature::default()
        });
        let moved = renames(&[
            ("01-Core/vcs/Panel.md", "01-Core/ui/Panel.md"),
            ("01-Core/vcs/Log.md", "01-Core/ui/Log.md"),
            ("01-Core/vcs/Log.openui", "01-Core/ui/Log.openui"),
        ]);
        let meta = vault(&[
            "01-Core/ui/Panel.md",
            "01-Core/ui/Log.md",
            "01-Core/ui/Tabs.md",
        ]);
        follow(&mut list, &moved, &meta);
        assert_eq!(
            list.features[0].members,
            ["01-Core/ui/Panel.md", "01-Core/ui/Log.md"]
        );
        assert_eq!(list.features[1].members, ["01-Core/ui"]);
        // No rule stands twice, so an agent can send the list again.
        let all: HashSet<&String> = list.members().collect();
        assert_eq!(all.len(), list.members().count());
        let placement = Placement::of(&list, &meta, Path::new("nowhere"));
        assert_eq!((placement.count(0), placement.count(1)), (2, 1));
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
