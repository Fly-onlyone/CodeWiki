//! What the software does: the first page of a repository, with a card for
//! each feature, and the page of a feature (`docs/looks/wiki-by-feature`).
//! Both are built from `features::View` and the notes of the sidebar on every
//! frame, so a sync or a new list shows at once.

use std::collections::HashMap;

use super::*;
use crate::doc::{Chip, Step, Tile, note as note_link};
use crate::features::{Feature, View};
use crate::icons::{Tinted, feature_icon};
use crate::names;
use crate::sidebar_features::in_order;
use crate::sidebar_tree::Note;

/// How many packages the first page shows before it leads to the overview of
/// the code, which lists them all.
const PACKAGES_SHOWN: usize = 24;
/// How many notes the page of a feature without parts lists.
const NOTES_SHOWN: usize = 24;
/// The overview of the code.
const CODE_OVERVIEW: &str = "01-Core/_index.md";
/// The zone of the notes about how the software is built and released.
const OPERATIONS: &str = "05-Operations/";
/// What a user says to a coding agent to get a list of features.
const ASK: &str = "Write the feature list of this project with CodeLore.";

/// How to get a list of features, in one line.
pub fn how_to_list() -> String {
    format!("To see here what the software does, ask your coding agent: {ASK}")
}

/// Why the list of features cannot be used.
pub fn fault_line(fault: &str) -> String {
    format!("The list of features cannot be used. {fault}")
}

fn count_of(notes: usize) -> String {
    match notes {
        1 => "1 note".into(),
        notes => format!("{notes} notes"),
    }
}

/// The place of the features of `project` while the answer about them is on
/// its way.
pub fn no_features_yet(project: &str) -> Doc {
    let mut doc = Doc::note(project);
    doc.push(Block::Empty("Reading the features…".into()));
    doc
}

/// The first page of the repository `project`: what it does, feature by
/// feature, or the packages of its code where nobody wrote the features down.
/// `notes` are those of the sidebar.
pub fn first_page(view: &View, project: &str, notes: &[Note]) -> Doc {
    let mut doc = Doc::note(project);
    if !view.says.is_empty() {
        doc = doc.lead(&view.says);
    }
    if let Some(fault) = &view.fault {
        doc.push(Block::Alert {
            tone: Tone::Warning,
            text: fault_line(fault),
            button: None,
        });
    }
    if view.listed {
        doc.heading("What It Does");
        let tile = |feature: &Feature| Tile {
            icon: feature_icon(&feature.icon),
            title: feature.name.clone(),
            text: feature.says.clone(),
            count: None,
            action: Action::Feature(feature.name.clone()),
        };
        doc.push(Block::Tiles(view.features.iter().map(tile).collect()));
    } else {
        push_packages(&mut doc, view, notes);
    }
    push_operations(&mut doc, notes);
    doc
}

/// The packages in place of the features, and how to get the features.
fn push_packages(doc: &mut Doc, view: &View, notes: &[Note]) {
    if view.packages.is_empty() {
        doc.push(Block::Text(vec![
            text("To see here what the software does, ask your coding agent: "),
            strong(ASK),
        ]));
        return;
    }
    doc.heading("Packages");
    doc.push(Block::Text(vec![
        text(
            "These are the packages of the code. To see what the software does instead, ask your \
             coding agent: ",
        ),
        strong(ASK),
    ]));
    let tile = |package: &crate::features::Package| Tile {
        icon: feature_icon("box"),
        title: package.name.clone(),
        text: package.says.clone(),
        count: Some(count_of(package.notes as usize)),
        action: Action::Note(package.note.clone()),
    };
    let shown = view.packages.iter().take(PACKAGES_SHOWN);
    doc.push(Block::Tiles(shown.map(tile).collect()));
    let all = view.packages.len();
    if all > PACKAGES_SHOWN && notes.iter().any(|note| note.path == CODE_OVERVIEW) {
        doc.push(Block::Buttons(vec![
            Press::new(
                format!("Show All {all} Packages"),
                Action::Note(CODE_OVERVIEW.into()),
            )
            .icon(icons::OVERVIEW),
        ]));
    }
}

/// How the software is built, tested and released, a chip for each note.
fn push_operations(doc: &mut Doc, notes: &[Note]) {
    let operations = notes
        .iter()
        .filter(|note| note.path.starts_with(OPERATIONS) && !note.is_map())
        .collect();
    let chips: Vec<Chip> = in_order(None, operations)
        .into_iter()
        .map(|note| Chip {
            icon: Some(Tinted::of(icons::BACKSTAGE)),
            label: note.label.clone(),
            code: false,
            action: Some(Action::Note(note.path.to_string())),
        })
        .collect();
    if !chips.is_empty() {
        doc.heading(names::BACKSTAGE);
        doc.push(Block::Chips(chips));
    }
}

/// The page of `feature`, one of `view`: what happens when it is used, its
/// parts, where its code is and which features are close to it. `notes` are
/// those of the sidebar.
pub fn feature_page<'a>(view: &View, feature: &Feature, notes: &'a [Note<'a>]) -> Doc {
    let by_path: HashMap<&str, &Note> = notes.iter().map(|note| (note.path, note)).collect();
    // In the order of the sidebar, so that a part opens on the first note
    // of its folder there.
    let found = |paths: &[String]| {
        let found = paths.iter().filter_map(|path| by_path.get(path.as_str()));
        in_order(Some(feature), found.copied().collect())
    };
    let own = found(&feature.notes);
    let parts: Vec<Tile> = feature
        .parts
        .iter()
        .filter_map(|part| {
            let notes = found(&part.notes);
            Some(Tile {
                icon: Tinted::of(icons::FOLDER),
                title: part.name.clone(),
                text: part.says.clone(),
                count: Some(count_of(notes.len())),
                action: Action::Note(notes.first()?.path.to_string()),
            })
        })
        .collect();

    let mut doc = Doc::note(&feature.name).icon(feature_icon(&feature.icon));
    if !feature.says.is_empty() {
        doc = doc.lead(&feature.says);
    }
    if own.is_empty() && parts.is_empty() {
        doc.push(Block::Empty(
            "The code of this feature is gone from the repository.".into(),
        ));
    } else {
        push_steps(&mut doc, feature, &by_path);
        if parts.is_empty() {
            push_notes(&mut doc, feature, &own);
        } else {
            doc.heading("Its Parts");
            doc.push(Block::Tiles(parts));
        }
    }
    push_places(&mut doc, feature);
    push_close(&mut doc, view, feature);
    doc
}

fn push_steps(doc: &mut Doc, feature: &Feature, notes: &HashMap<&str, &Note>) {
    if feature.steps.is_empty() {
        return;
    }
    doc.heading(if feature.steps_title.is_empty() {
        "How It Happens"
    } else {
        &feature.steps_title
    });
    let steps = feature.steps.iter().map(|step| {
        let mut under = Vec::new();
        if let Some(path) = &step.note {
            let label = notes
                .get(path.as_str())
                .map_or_else(|| names::note_name(path), |note| note.label.clone());
            under.push(note_link(label, path));
        }
        if !step.says.is_empty() {
            // Two spaces keep the sentence apart from the link's name.
            let gap = if under.is_empty() { "" } else { "  " };
            under.push(text(format!("{gap}{}", step.says)));
        }
        Step {
            does: step.does.clone(),
            under,
        }
    });
    doc.push(Block::Steps(steps.collect()));
}

/// The notes of a feature that has no parts.
fn push_notes(doc: &mut Doc, feature: &Feature, notes: &[&Note]) {
    doc.heading("Its Notes");
    let row = |note: &&Note| {
        let open = Action::Note(note.path.to_string());
        Row::new(icons::NOTE, &note.label, open)
    };
    doc.push(Block::Rows(
        notes.iter().take(NOTES_SHOWN).map(row).collect(),
    ));
    let more = notes.len().saturating_sub(NOTES_SHOWN);
    if more > 0 {
        doc.push(Block::Caption(format!(
            "{more} more in the sidebar, under {}.",
            feature.name
        )));
    }
}

fn push_places(doc: &mut Doc, feature: &Feature) {
    if feature.places.is_empty() {
        return;
    }
    doc.heading("Where In The Code");
    let chip = |place: &crate::features::Place| Chip {
        icon: None,
        label: place.name.clone(),
        code: true,
        action: place.note.clone().map(Action::Note),
    };
    doc.push(Block::Chips(feature.places.iter().map(chip).collect()));
    doc.push(Block::Caption(
        "Names you will meet in the code. A Ctrl+click on a note opens it in a tab of its own."
            .into(),
    ));
}

fn push_close(doc: &mut Doc, view: &View, feature: &Feature) {
    let chips: Vec<Chip> = feature
        .close
        .iter()
        .filter_map(|name| view.feature(name))
        .map(|other| Chip {
            icon: Some(feature_icon(&other.icon)),
            label: other.name.clone(),
            code: false,
            action: Some(Action::Feature(other.name.clone())),
        })
        .collect();
    if !chips.is_empty() {
        doc.heading("Close To It");
        doc.push(Block::Chips(chips));
    }
}
