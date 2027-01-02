use super::*;
use crate::features::Step;
use crate::sidebar_tree::{Tree, drawn, first_match, folder_ids, vault_folder, way_to};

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

fn paths(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

fn a_part(name: &str, notes: &[&str]) -> Part {
    Part {
        name: name.into(),
        says: String::new(),
        notes: paths(notes),
    }
}

/// Two features, one of them without a note left, and a part behind the
/// scenes.
fn view() -> View {
    View {
        listed: true,
        name: "Feather".into(),
        features: vec![
            Feature {
                name: "Git".into(),
                icon: "branch".into(),
                note: Some("Features/Git (feature).md".into()),
                notes: paths(&["01-Core/git/Blame.md", "01-Core/git/Store.md"]),
                parts: vec![
                    a_part(
                        "The Commit Window",
                        &["01-Core/git_ui/Changes.md", "01-Core/git_ui/Panel.md"],
                    ),
                    a_part("Conflicts", &[]),
                ],
                steps: vec![Step {
                    note: Some("01-Core/git_ui/Panel.md".into()),
                    ..Step::default()
                }],
                ..Feature::default()
            },
            Feature {
                name: "Fax".into(),
                ..Feature::default()
            },
        ],
        behind: vec![a_part("The Framework", &["01-Core/gpui/App.md"])],
        tests: paths(&["01-Core/evals/Before.md"]),
        not_placed: paths(&["01-Core/new/New.md"]),
        ..View::default()
    }
}

fn vault() -> Vec<Note<'static>> {
    let mut notes: Vec<Note> = [
        "_HOME.md",
        "Loose.md",
        "00-Architecture/Startup Flow.md",
        "00-Architecture/_index.md",
        "01-Core/_index.md",
        "01-Core/evals/Before.md",
        "01-Core/evals/Gone.md",
        "01-Core/git/Blame.md",
        "01-Core/git/Store.md",
        "01-Core/git_ui/Changes.md",
        "01-Core/git_ui/Panel.md",
        "01-Core/gpui/App.md",
        "01-Core/new/New.md",
        "01-Core/old/Old.md",
        "03-Integrations/serde.md",
        "05-Operations/Build And Test.md",
        "06-Runbooks/Restore.md",
        "Features/Git (feature).md",
    ]
    .into_iter()
    .map(note)
    .collect();
    // The answer names neither: one is gone, one came after it.
    for note in &mut notes {
        note.backstage = note.path.starts_with("01-Core/evals/");
    }
    notes
}

/// Every row with its depth, as the sidebar draws it with each folder open.
fn outline(zones: &[Zone]) -> Vec<String> {
    fn walk(content: &Content, depth: usize, out: &mut Vec<String>) {
        let pad = "  ".repeat(depth);
        let row = |row: &Row| format!("{pad}{}", row.label());
        out.extend(content.before.iter().map(row));
        for folder in &content.folders {
            out.push(format!("{pad}{} {}", folder.name, folder.notes));
            walk(&folder.content, depth + 1, out);
        }
        out.extend(content.after.iter().map(row));
        if let Some(rest) = &content.rest {
            out.push(format!("{pad}{} {}", rest.name, rest.notes));
            walk(&rest.content, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    for zone in zones {
        out.push(format!("# {}", zone.name));
        walk(&zone.content, 0, &mut out);
    }
    out
}

#[test]
fn each_note_stands_in_one_place_under_what_it_is_for() {
    let (notes, view) = (vault(), view());
    let zones = layout(&notes, &view, "");
    assert_eq!(
        outline(&zones),
        [
            "# Features",
            "Git 4",
            "  The Commit Window 2",
            // The step names it.
            "    Panel",
            "    Changes",
            "  Blame",
            "  Store",
            "Fax 0",
            "# behind",
            "Behind The Scenes 10",
            "  The Framework 1",
            "    App",
            "  Tests And Tools 2",
            "    evals 2",
            "      Before",
            "      Gone",
            "  Not Placed Yet 2",
            "    new 1",
            "      New",
            "    old 1",
            "      Old",
            "  How It Fits Together 1",
            "    Startup Flow",
            "  Libraries 1",
            "    serde",
            "  Build And Release 1",
            "    Build And Test",
            "  Runbooks 1",
            "    Restore",
            "  Loose",
        ]
    );
    let mut shown: Vec<&str> = drawn(&zones).iter().map(|row| row.note.path).collect();
    shown.sort_unstable();
    let mut all: Vec<&str> = notes
        .iter()
        .filter(|note| !note.is_map() && note.path != "Features/Git (feature).md")
        .map(|note| note.path)
        .collect();
    all.sort_unstable();
    assert_eq!(shown, all);
}

#[test]
fn a_note_two_features_name_is_in_the_first() {
    let notes = vault();
    let mut view = view();
    view.features[1].notes = paths(&["01-Core/git/Blame.md", "01-Core/nowhere/Gone.md"]);
    let zones = layout(&notes, &view, "");
    let counts: Vec<usize> = zones[0].content.folders.iter().map(|f| f.notes).collect();
    assert_eq!(counts, [4, 0]);
}

#[test]
fn a_long_list_shows_its_first_notes_and_keeps_the_rest_in_a_folder() {
    let names: Vec<String> = (10..22).map(|n| format!("01-Core/a/N{n}.md")).collect();
    let notes: Vec<Note> = names.iter().map(|path| note(path)).collect();
    let listed = |count: usize| View {
        listed: true,
        features: vec![Feature {
            name: "A".into(),
            notes: names[..count].to_vec(),
            ..Feature::default()
        }],
        ..View::default()
    };
    // Ten still show as they are.
    let view = listed(10);
    let zones = layout(&notes, &view, "");
    let a = &zones[0].content.folders[0];
    assert_eq!(a.content.after.len(), 10);
    assert!(a.content.rest.is_none());

    let view = listed(12);
    let zones = layout(&notes, &view, "");
    let a = &zones[0].content.folders[0];
    assert_eq!((a.notes, a.content.after.len()), (12, 8));
    let more = a.content.rest.as_ref().unwrap();
    assert_eq!((more.name.as_str(), more.notes), ("More Notes", 4));
    assert_eq!(more.kind, Kind::More);
    assert!(folder_ids(&zones).contains(&"feature/A//more"));
    // A note in it is found there.
    assert_eq!(
        way_to(&zones, "01-Core/a/N21.md").unwrap(),
        ["feature/A//more", "feature/A"]
    );
    // A filter leaves nothing in a folder to open.
    let zones = layout(&notes, &view, "n1");
    let a = &zones[0].content.folders[0];
    assert_eq!(a.content.before.len(), 10);
    assert!(a.content.rest.is_none());
}

#[test]
fn a_filter_finds_a_note_by_its_name_its_feature_and_its_part() {
    let (notes, view) = (vault(), view());
    assert_eq!(
        outline(&layout(&notes, &view, " commit ")),
        [
            "# Features",
            "Git 2",
            "  The Commit Window 2",
            "    Panel",
            "    Changes",
        ]
    );
    // The feature's name brings all its notes, those matched by name first.
    let zones = layout(&notes, &view, "git");
    let git = &zones[0].content.folders[0];
    assert_eq!(git.notes, 4);
    assert_eq!(&git.name[git.matched.clone().unwrap()], "Git");
    // A word of a name has to start with it.
    assert!(layout(&notes, &view, "ramework").is_empty());
    let zones = layout(&notes, &view, "store");
    assert_eq!(first_match(&zones), Some("01-Core/git/Store.md"));
    assert_eq!(
        outline(&zones),
        [
            "# Features",
            "Git 1",
            "  Store",
            "# behind",
            "Behind The Scenes 1",
            "  Runbooks 1",
            "    Restore"
        ]
    );
    assert!(layout(&notes, &view, "zzz").is_empty());
}

#[test]
fn the_packages_stand_in_for_the_features_nobody_wrote() {
    let mut notes: Vec<Note> = [
        "00-Architecture/Startup Flow.md",
        "01-Core/crates/app/app.md",
        "01-Core/crates/app/inner/inner.md",
        "01-Core/crates/core/Paths.md",
        "01-Core/crates/core/core.md",
        "01-Core/crates/core/io/Read.md",
        "01-Core/crates/core/tests/Old.md",
        "01-Core/tools/Loose Tool.md",
    ]
    .into_iter()
    .map(note)
    .collect();
    notes[6].backstage = true;
    let package = |name: &str, note: &str| Package {
        name: name.into(),
        note: note.into(),
        ..Package::default()
    };
    let view = View {
        packages: vec![
            package("app", "01-Core/crates/app/app.md"),
            package("core", "01-Core/crates/core/core.md"),
            package("inner", "01-Core/crates/app/inner/inner.md"),
        ],
        ..View::default()
    };
    let zones = layout(&notes, &view, "");
    assert_eq!(
        outline(&zones),
        [
            "# Packages",
            "core 3",
            "  io 1",
            "    Read",
            "  core",
            "  Paths",
            "app 1",
            "  app",
            "inner 1",
            "  inner",
            "# behind",
            "Behind The Scenes 3",
            "  Tests And Tools 1",
            "    crates / core / tests 1",
            "      Old",
            "  How It Fits Together 1",
            "    Startup Flow",
            "  Code 1",
            "    tools 1",
            "      Loose Tool",
        ]
    );
    // The folder below a package is found as in the tree by folder.
    assert_eq!(
        outline(&layout(&notes, &view, "io")),
        ["# Packages", "core 1", "  io 1", "    Read"]
    );
}

#[test]
fn the_folders_are_none_of_the_vaults_and_are_kept_like_them() {
    let (notes, view) = (vault(), view());
    let zones = layout(&notes, &view, "");
    let ids = folder_ids(&zones);
    assert!(ids.iter().all(|id| id.starts_with("feature/")), "{ids:?}");
    // None of them can be moved behind the scenes.
    for folder in &zones[0].content.folders {
        let (path, _) = vault_folder(folder).unwrap();
        assert_ne!(sidebar_tree::place(path).0, CODE);
    }
    let mut tree = Tree::default();
    tree.expand_all(way_to(&zones, "01-Core/git_ui/Panel.md").unwrap());
    assert!(tree.is_open("feature/Git"));
    assert!(tree.is_open("feature/Git/The Commit Window"));
    assert!(!tree.is_open("01-Core/git_ui"));
    assert!(tree.expand_all(ids.iter().copied()));
    assert_eq!(Tree::from_text(&tree.to_text()), tree);
}

#[test]
fn a_note_a_person_wrote_beside_those_of_the_features_is_listed() {
    let mut notes = vault();
    notes.push(note("Features/My Plans.md"));
    let view = view();
    let zones = layout(&notes, &view, "");
    let titles: Vec<&str> = drawn(&zones).iter().map(|row| row.note.title).collect();
    assert!(titles.contains(&"My Plans"), "{titles:?}");
    assert!(!titles.contains(&"Git (feature)"), "{titles:?}");
}
