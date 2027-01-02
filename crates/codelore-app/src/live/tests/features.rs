use crate::doc::{Action, Block, Doc};
use crate::features::{Feature, Package, Part, Place, Step, View};
use crate::icons;
use crate::live::{feature_page, first_page};
use crate::sidebar_tree::Note;

fn note(path: &str) -> Note<'_> {
    let file = path.rsplit('/').next().unwrap();
    let title = file.strip_suffix(".md").unwrap();
    Note {
        path,
        title,
        label: title.to_string(),
        backstage: false,
        leads: false,
    }
}

fn vault() -> Vec<Note<'static>> {
    [
        "01-Core/_index.md",
        "01-Core/git/Store.md",
        "01-Core/git_ui/Changes.md",
        "01-Core/git_ui/Panel.md",
        "01-Core/editor/Editor.md",
        "05-Operations/_index.md",
        "05-Operations/Release.md",
        "05-Operations/Build And Test.md",
    ]
    .map(note)
    .into()
}

fn paths(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

fn view() -> View {
    View {
        listed: true,
        name: "Feather".into(),
        says: "A fast IDE.".into(),
        features: vec![
            Feature {
                name: "Git".into(),
                icon: "branch".into(),
                says: "Commits and branches.".into(),
                notes: paths(&["01-Core/git/Store.md"]),
                parts: vec![
                    Part {
                        name: "The Commit Window".into(),
                        says: "Choose files.".into(),
                        notes: paths(&["01-Core/git_ui/Changes.md", "01-Core/git_ui/Panel.md"]),
                    },
                    Part {
                        name: "Conflicts".into(),
                        says: "Merges files.".into(),
                        notes: paths(&["01-Core/gone/Merge.md"]),
                    },
                ],
                steps_title: "How A Commit Happens".into(),
                steps: vec![
                    Step {
                        does: "You tick files.".into(),
                        note: Some("01-Core/git_ui/Panel.md".into()),
                        says: "It shows the changes.".into(),
                    },
                    Step {
                        does: "Git writes the commit.".into(),
                        ..Step::default()
                    },
                ],
                places: vec![
                    Place {
                        name: "git_ui".into(),
                        note: Some("01-Core/git_ui/_index.md".into()),
                    },
                    Place {
                        name: "libgit".into(),
                        note: None,
                    },
                ],
                close: paths(&["Editing", "Gone"]),
                ..Feature::default()
            },
            Feature {
                name: "Editing".into(),
                icon: "edit".into(),
                says: "Type and undo.".into(),
                notes: paths(&["01-Core/editor/Editor.md"]),
                ..Feature::default()
            },
        ],
        ..View::default()
    }
}

fn page(view: &View, name: &str) -> Doc {
    feature_page(view, view.feature(name).unwrap(), &vault())
}

#[test]
fn the_first_page_has_a_card_for_each_feature() {
    let doc = first_page(&view(), "Feather", &vault());
    assert_eq!(doc.title, "Feather");
    assert_eq!(doc.lead.as_deref(), Some("A fast IDE."));
    assert!(doc.as_note);
    assert_eq!(doc.headings(), ["What It Does", "Behind The Scenes"]);
    assert!(doc.words().contains("Git — Commits and branches."));
    assert_eq!(
        doc.actions(),
        [
            Action::Feature("Git".into()),
            Action::Feature("Editing".into()),
            Action::Note("05-Operations/Build And Test.md".into()),
            Action::Note("05-Operations/Release.md".into()),
        ]
    );
    // A repository without notes about its operations.
    let doc = first_page(&view(), "Feather", &[]);
    assert_eq!(doc.headings(), ["What It Does"]);
}

#[test]
fn the_packages_say_how_to_get_the_features() {
    let package = |n: usize| Package {
        name: format!("crate-{n}"),
        note: format!("01-Core/crate-{n}/crate-{n}.md"),
        says: "One of many.".into(),
        notes: n as u64,
    };
    let bare = |count: usize| View {
        packages: (1..=count).map(package).collect(),
        ..View::default()
    };
    let doc = first_page(&bare(24), "gpui-mui", &vault());
    assert_eq!(doc.headings(), ["Packages", "Behind The Scenes"]);
    let words = doc.words();
    assert!(words.contains(
        "These are the packages of the code. To see what the software does instead, ask your \
         coding agent: Write the feature list of this project with CodeLore."
    ));
    assert!(words.contains("crate-1 — One of many. (1 note)"));
    assert!(words.contains("crate-24 — One of many. (24 notes)"));
    assert!(!words.contains("Show All"));
    // More than the page shows: the overview lists them all.
    let doc = first_page(&bare(30), "gpui-mui", &vault());
    assert!(doc.words().contains("Show All 30 Packages"));
    assert!(!doc.words().contains("crate-25"));
    assert!(
        doc.actions()
            .contains(&Action::Note("01-Core/_index.md".into()))
    );
}

#[test]
fn a_list_that_cannot_be_read_is_said() {
    let view = View {
        fault: Some("features.json cannot be read".into()),
        ..View::default()
    };
    let doc = first_page(&view, "gpui-mui", &[]);
    assert!(doc.words().contains("features.json cannot be read"));
    assert!(matches!(doc.blocks[0], Block::Alert { .. }));
}

#[test]
fn a_feature_shows_its_steps_its_parts_and_its_code() {
    let doc = page(&view(), "Git");
    assert_eq!(doc.icon, Some(icons::feature_icon("branch")));
    assert_eq!(
        doc.headings(),
        [
            "How A Commit Happens",
            "Its Parts",
            "Where In The Code",
            "Close To It"
        ]
    );
    let words = doc.words();
    assert!(words.contains("You tick files. | Panel  It shows the changes."));
    assert!(words.contains("The Commit Window — Choose files. (2 notes)"));
    // No note of it is left.
    assert!(!words.contains("Conflicts"));
    assert!(words.contains("git_ui / libgit"));
    assert_eq!(
        doc.actions(),
        [
            Action::Note("01-Core/git_ui/Panel.md".into()),
            // The part opens on the note a step names, as in the sidebar.
            Action::Note("01-Core/git_ui/Panel.md".into()),
            Action::Note("01-Core/git_ui/_index.md".into()),
            Action::Feature("Editing".into()),
        ]
    );
}

#[test]
fn a_feature_without_parts_lists_its_notes() {
    let doc = page(&view(), "Editing");
    assert_eq!(doc.headings(), ["Its Notes"]);
    assert_eq!(
        doc.actions(),
        [Action::Note("01-Core/editor/Editor.md".into())]
    );

    let names: Vec<String> = (10..40).map(|n| format!("01-Core/a/N{n}.md")).collect();
    let notes: Vec<Note> = names.iter().map(|path| note(path)).collect();
    let mut view = view();
    view.features[1].notes = names.clone();
    let doc = feature_page(&view, &view.features[1], &notes);
    assert_eq!(doc.actions().len(), 24);
    assert!(
        doc.words()
            .contains("6 more in the sidebar, under Editing.")
    );
}

#[test]
fn a_feature_whose_code_is_gone_says_so() {
    let mut view = view();
    view.features[0].notes.clear();
    view.features[0].parts.remove(0);
    let doc = page(&view, "Git");
    assert!(
        doc.words()
            .contains("The code of this feature is gone from the repository.")
    );
    assert!(!doc.words().contains("You tick files."));
}
