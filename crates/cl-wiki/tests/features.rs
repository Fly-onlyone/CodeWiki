//! What the software does, by feature: the list a coding agent writes, the
//! notes rules make of it, and what becomes of it when the code changes.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use cl_parse::scan_repo;
use cl_vault::features::{Feature, Features, Part, Project, Step, Steps, features_file};
use cl_vault::{ProposalStatus, VaultMeta, proposal};
use cl_wiki::features::{self, Outcome, Submission};
use cl_wiki::{Report, analyze, explanations, generate, service};

const TRADING: &str = "Features/Trading (feature).md";
const COMMANDS: &str = "Features/Command Line (feature).md";

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join("obsidian").join(rel)).unwrap()
}

/// A workspace of a library and a program, synced once.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(
        r,
        "crates/engine/Cargo.toml",
        "[package]\nname = \"engine\"\ndescription = \"Order matching\"\n",
    );
    write(
        r,
        "crates/engine/src/lib.rs",
        "//! Order matching.\npub mod book;\npub mod pricing;\n",
    );
    write(
        r,
        "crates/engine/src/book.rs",
        "//! The order book.\nuse crate::pricing::Price;\n\n/// Holds resting orders, best price first.\npub struct OrderBook { best: Price }\n\nimpl OrderBook {\n    /// Create an empty book.\n    pub fn new() -> Self { Self { best: Price::zero() } }\n    /// Insert an order at `price`.\n    pub fn insert(&mut self, price: Price) { self.best = price; }\n    /// Best resting price.\n    pub fn best(&self) -> Price { self.best }\n}\n",
    );
    write(
        r,
        "crates/engine/src/pricing.rs",
        "//! Price arithmetic.\n\n/// A price in integer ticks.\n#[derive(Clone, Copy)]\npub struct Price(pub u64);\n\nimpl Price {\n    /// The zero price.\n    pub fn zero() -> Self { Price(0) }\n}\n",
    );
    add_crate(
        r,
        "cli",
        "main.rs",
        "use engine::book::OrderBook;\nuse engine::pricing::Price;\n\nfn main() {\n    let mut book = OrderBook::new();\n    book.insert(Price::zero());\n    let _ = book.best();\n}\n",
    );
    sync(r);
    dir
}

fn add_crate(root: &Path, name: &str, file: &str, code: &str) {
    write(
        root,
        &format!("crates/{name}/Cargo.toml"),
        &format!(
            "[package]\nname = \"{name}\"\n[dependencies]\nengine = {{ path = \"../engine\" }}\n"
        ),
    );
    write(root, &format!("crates/{name}/src/{file}"), code);
}

fn sync(root: &Path) -> Report {
    let facts = scan_repo(root).unwrap();
    generate(root, &facts, &analyze(&facts), None).unwrap()
}

/// Every note of the vault, by its path.
fn notes(root: &Path) -> BTreeMap<String, String> {
    VaultMeta::load(&root.join("obsidian"))
        .unwrap()
        .notes
        .values()
        .map(|e| (e.path.clone(), read(root, &e.path)))
        .collect()
}

fn base(root: &Path) -> String {
    Features::load(&root.join("obsidian"))
        .unwrap()
        .map_or("none".to_string(), |list| list.hash())
}

fn step(does: &str, note: &str, says: &str) -> Step {
    Step {
        does: does.into(),
        note: note.into(),
        says: says.into(),
    }
}

/// A list that is right for [`repo`].
fn list(root: &Path) -> Submission {
    Submission {
        base: base(root),
        model: Some("claude-code".into()),
        project: Some(Project {
            name: "Exchange".into(),
            says: "A small market for orders.".into(),
        }),
        features: vec![
            Feature {
                name: "Trading".into(),
                icon: "swap".into(),
                says: "Takes an order and keeps the best price on top.".into(),
                members: vec!["01-Core/engine".into()],
                parts: vec![Part {
                    name: "Prices".into(),
                    says: "What an order costs.".into(),
                    members: vec!["01-Core/engine/Pric*".into()],
                }],
                steps: Some(Steps {
                    title: "How An Order Gets In".into(),
                    list: vec![
                        step("You name a price.", "01-Core/engine/Price.md", ""),
                        step(
                            "The order waits with the others.",
                            "OrderBook",
                            "The best one comes first.",
                        ),
                    ],
                }),
                close: vec!["Command Line".into()],
                was: None,
            },
            Feature {
                name: "Command Line".into(),
                icon: "terminal".into(),
                says: "Places an order without a window.".into(),
                members: vec!["01-Core/cli/".into()],
                ..Feature::default()
            },
        ],
        behind: Vec::new(),
    }
}

fn saved(root: &Path) {
    match features::submit(root, &list(root)).unwrap() {
        // The answer names the base of the list as it is now.
        Outcome::Saved { base: now, .. } => assert_eq!(now, base(root)),
        other => panic!("{other:?}"),
    }
}

fn refused(root: &Path, change: impl Fn(&mut Submission)) -> String {
    let mut sent = list(root);
    change(&mut sent);
    match features::submit(root, &sent).unwrap() {
        Outcome::Issues { issues } => issues.join("\n"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_vault_without_a_list_shows_its_packages_and_gets_no_note() {
    let dir = repo();
    let root = dir.path();
    let view = features::view(root).unwrap();
    assert!(!view.listed && view.features.is_empty());
    let packages: Vec<&str> = view.packages.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(packages, ["engine", "cli"], "the largest first");
    assert_eq!(view.packages[0].says, "Order matching.");
    assert!(!root.join("obsidian/Features").exists());
    assert!(!read(root, "_HOME.md").contains("What it does"));
    assert!(sync(root).written.is_empty());
}

#[test]
fn a_list_gives_each_feature_a_note_and_moves_no_other() {
    let dir = repo();
    let root = dir.path();
    let before = notes(root);
    saved(root);
    assert_eq!(notes(root), before, "the list alone changes no note");

    let report = sync(root);
    assert!(report.written.contains(&TRADING.to_string()), "{report:?}");
    assert!(report.empty_features.is_empty() && report.not_placed.is_empty());
    for (path, text) in notes(root) {
        let new = path.starts_with("Features/") || path == "_HOME.md";
        assert!(new || before[&path] == text, "{path}");
    }
    let note = read(root, TRADING);
    for line in [
        "# Trading\n\n> Takes an order and keeps the best price on top.\n",
        "## How An Order Gets In\n\n1. You name a price. [[Price]]\n2. The order waits with the others. [[OrderBook]]: The best one comes first.\n",
        "## Its parts\n\n- **Prices**: What an order costs. In [[01-Core/engine/_index|engine]].\n",
        "## Where in the code\n\n- [[01-Core/engine/_index|engine]]\n",
        "## Close to it\n\n- [[Features/Command Line (feature)|Command Line]]\n",
    ] {
        assert!(note.contains(line), "{line}\n----\n{note}");
    }
    let home = read(root, "_HOME.md");
    assert!(
        home.contains("What it does\n\n- [[Features/Trading (feature)|Trading]] — takes an order")
    );

    // The next sync has nothing to do.
    let report = sync(root);
    assert!(report.written.is_empty() && report.merged.is_empty());
    assert_eq!(report.link_rate, 1.0);
}

#[test]
fn the_view_puts_each_note_in_one_place() {
    let dir = repo();
    let root = dir.path();
    saved(root);
    sync(root);
    let view = features::view(root).unwrap();
    assert!(view.listed && !view.edited);
    assert_eq!(
        (&view.name[..], &view.features[0].icon[..]),
        ("Exchange", "swap")
    );
    let trading = &view.features[0];
    assert_eq!(trading.note.as_deref(), Some(TRADING));
    assert!(
        trading.parts[0]
            .notes
            .contains(&"01-Core/engine/Price.md".to_string())
    );
    assert!(
        trading
            .notes
            .contains(&"01-Core/engine/OrderBook.md".to_string())
    );
    assert!(
        !trading
            .notes
            .contains(&"01-Core/engine/Price.md".to_string())
    );
    assert_eq!(
        trading.steps[1].note.as_deref(),
        Some("01-Core/engine/OrderBook.md")
    );
    assert_eq!(trading.places[0].name, "engine");
    assert_eq!(view.features[1].notes, ["01-Core/cli/cli.md"]);
    assert!(view.not_placed.is_empty() && view.packages.is_empty());
}

#[test]
fn a_list_with_faults_is_not_saved_and_each_fault_is_named() {
    let dir = repo();
    let root = dir.path();
    type Change = Box<dyn Fn(&mut Submission)>;
    let cases: Vec<(&str, Change)> = vec![
        (
            "`engine` is the name of a package",
            Box::new(|s| s.features[0].name = "engine".into()),
        ),
        (
            "`OrderBook` is a word of the code",
            Box::new(|s| s.features[0].says = "Keeps the OrderBook.".into()),
        ),
        (
            "`01-Core/nowhere` names no note",
            Box::new(|s| s.features[1].members.push("01-Core/nowhere".into())),
        ),
        (
            "`01-Core/cli` stands twice",
            Box::new(|s| s.features[0].members.push("01-Core/cli".into())),
        ),
        (
            "no icon is called `zebra`",
            Box::new(|s| s.features[0].icon = "zebra".into()),
        ),
        (
            "there is no note `Nobody`",
            Box::new(|s| s.features[0].steps.as_mut().unwrap().list[0].note = "Nobody".into()),
        ),
        (
            "`Nowhere` is no other feature",
            Box::new(|s| s.features[0].close = vec!["Nowhere".into()]),
        ),
        (
            "two features are called `Trading`",
            Box::new(|s| s.features[1].name = "Trading".into()),
        ),
        (
            "0 features; a list has 1 to 20",
            Box::new(|s| s.features.clear()),
        ),
        (
            "notes are in no feature: `01-Core/engine`",
            Box::new(|s| {
                s.features.remove(0);
            }),
        ),
        ("`project` is missing", Box::new(|s| s.project = None)),
        (
            "the project: its name has 91 characters",
            Box::new(|s| s.project.as_mut().unwrap().name = "Exchanges ".repeat(9) + "!"),
        ),
        (
            "`Trading` has no sentence",
            Box::new(|s| s.features[0].says = " ".into()),
        ),
    ];
    for (said, change) in cases {
        let issues = refused(root, change);
        assert!(issues.contains(said), "{said}\n----\n{issues}");
    }
    assert!(!features_file(&root.join("obsidian")).exists());

    // Written from an old brief.
    saved(root);
    let mut late = list(root);
    late.base = "none".into();
    let outcome = features::submit(root, &late).unwrap();
    assert!(matches!(outcome, Outcome::Changed { .. }), "{outcome:?}");
}

#[test]
fn a_list_that_a_person_edited_changes_only_with_their_yes() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    saved(root);
    // An agent's own list is replaced.
    let mut next = list(root);
    next.features[1].says = "Orders from a script.".into();
    assert!(matches!(
        features::submit(root, &next).unwrap(),
        Outcome::Saved { .. }
    ));

    let file = features_file(&vault);
    let mine = fs::read_to_string(&file)
        .unwrap()
        .replace("Orders from a script.", "My own words.");
    fs::write(&file, &mine).unwrap();
    assert!(features::view(root).unwrap().edited);
    let Outcome::Proposed { proposal: id, .. } = features::submit(root, &list(root)).unwrap()
    else {
        panic!("not proposed")
    };
    assert_eq!(fs::read_to_string(&file).unwrap(), mine);
    // A sync leaves the proposal alone, and writes the person's words.
    sync(root);
    assert!(read(root, COMMANDS).contains("> My own words.\n"));
    let waiting = proposal::get(&vault, &id).unwrap();
    assert_eq!(waiting.status, ProposalStatus::Pending);
    assert_eq!(waiting.note_path, ".codelore/features.json");

    explanations::approve(root, &id).unwrap();
    let view = features::view(root).unwrap();
    assert_eq!(view.features[1].says, "Places an order without a window.");
    // The list stays the person's, as a note does: the next one asks again.
    assert!(view.edited);
    let mut next = list(root);
    next.features[1].says = "Orders from a script.".into();
    let outcome = features::submit(root, &next).unwrap();
    assert!(matches!(outcome, Outcome::Proposed { .. }), "{outcome:?}");
}

/// Change the note at `path` as its owner does in Obsidian.
fn write_in(root: &Path, path: &str) {
    let text = read(root, path) + "\nMy own line.\n";
    fs::write(root.join("obsidian").join(path), text).unwrap();
}

#[test]
fn a_file_that_a_person_wrote_is_never_written_over() {
    let dir = repo();
    let root = dir.path();
    // Two of the same name: the second is left out of the wiki's records.
    write(root, "obsidian/06-Mine/Trading (feature).md", "# Plans\n");
    write(
        root,
        &format!("obsidian/{TRADING}"),
        "# Trading\n\nWhat I know of it.\n",
    );
    saved(root);
    for _ in 0..2 {
        sync(root);
        assert!(read(root, TRADING).ends_with("What I know of it.\n"));
    }
    assert!(read(root, "06-Mine/Trading (feature).md").contains("Plans"));
}

#[test]
fn a_name_means_the_note_about_the_code_before_the_feature() {
    let dir = repo();
    let root = dir.path();
    let named = |root: &Path| {
        let mut sent = list(root);
        sent.features[0].name = "Price".into();
        sent.features[1].close.clear();
        sent.features[0].steps.as_mut().unwrap().list[0].note = "Price".into();
        sent
    };
    for _ in 0..2 {
        let outcome = features::submit(root, &named(root)).unwrap();
        assert!(matches!(outcome, Outcome::Saved { .. }), "{outcome:?}");
        sync(root);
        let view = features::view(root).unwrap();
        let step = view.features[0].steps[0].note.as_deref();
        assert_eq!(step, Some("01-Core/engine/Price.md"));
    }
    let read = |name: &str| cl_wiki::query::read_note(root, name).unwrap().info.path;
    assert_eq!(read("Price"), "01-Core/engine/Price.md");
    // A name that no other note has is the feature's.
    assert_eq!(read("command line"), COMMANDS);
    // Obsidian goes by the file's name, and no two files share one.
    let mut files = std::collections::BTreeSet::new();
    for path in notes(root).into_keys() {
        let file = path.rsplit('/').next().unwrap().to_lowercase();
        let map = file == "_index.md" || file == "_home.md";
        assert!(map || files.insert(file), "{path}");
    }
}

#[test]
fn a_new_name_takes_along_what_a_person_wrote() {
    let dir = repo();
    let root = dir.path();
    saved(root);
    sync(root);
    write_in(root, TRADING);
    let mut sent = list(root);
    sent.features[0].name = "Markets".into();
    let outcome = features::submit(root, &sent).unwrap();
    assert!(matches!(outcome, Outcome::Saved { .. }), "{outcome:?}");
    sync(root);
    let now = "Features/Markets (feature).md";
    assert!(read(root, now).contains("My own line."));
    assert!(!root.join("obsidian").join(TRADING).exists());
    assert_eq!(
        features::view(root).unwrap().features[0].note.as_deref(),
        Some(now)
    );

    // Only the letters change: the file follows.
    let mut sent = list(root);
    sent.features[0].name = "MARKETS".into();
    features::submit(root, &sent).unwrap();
    sync(root);
    let note = features::view(root).unwrap().features[0].note.clone();
    assert_eq!(note.as_deref(), Some("Features/MARKETS (feature).md"));
    assert!(read(root, "Features/MARKETS (feature).md").contains("My own line."));
}

#[test]
fn an_edited_note_whose_feature_went_stays_and_is_said() {
    let dir = repo();
    let root = dir.path();
    saved(root);
    sync(root);
    write_in(root, COMMANDS);
    // One feature for everything: none of the two is clearly the old one.
    let mut sent = list(root);
    sent.features.truncate(1);
    sent.features[0].close.clear();
    sent.features[0].members.push("01-Core/cli".into());
    let outcome = features::submit(root, &sent).unwrap();
    assert!(matches!(outcome, Outcome::Saved { .. }), "{outcome:?}");
    let report = sync(root);
    assert!(read(root, COMMANDS).contains("My own line."));
    let kept: Vec<&str> = report.kept_gone.iter().map(|k| k.path.as_str()).collect();
    assert_eq!(kept, [COMMANDS]);
}

#[test]
fn a_name_that_no_file_can_have_stops_no_sync() {
    let dir = repo();
    let root = dir.path();
    saved(root);
    let file = features_file(&root.join("obsidian"));
    let long = "Trading ".repeat(60);
    let text = fs::read_to_string(&file)
        .unwrap()
        .replace("\"name\": \"Trading\"", &format!("\"name\": \"{long}\""))
        .replace("\"name\": \"Command Line\"", "\"name\": \"Con\"");
    fs::write(&file, text).unwrap();
    sync(root);
    assert!(read(root, "Features/Con (feature).md").contains("# Con\n"));
    let view = features::view(root).unwrap();
    let note = view.features[0].note.clone().unwrap();
    assert!(note.chars().count() < 100, "{note}");
    assert!(read(root, &note).contains("keeps the best price"));
}

#[test]
fn a_feature_whose_code_went_stays_empty_and_new_code_is_not_placed() {
    let dir = repo();
    let root = dir.path();
    saved(root);
    sync(root);
    fs::remove_dir_all(root.join("crates/cli")).unwrap();
    add_crate(
        root,
        "web",
        "lib.rs",
        "//! Shows the market.\npub fn show() {}\n",
    );
    let report = sync(root);
    assert_eq!(report.empty_features, ["Command Line"]);
    assert!(
        report
            .not_placed
            .contains(&"01-Core/web/web.md".to_string())
    );
    let said = report.summary.join("\n");
    assert!(said.contains("1 feature holds no note any more"), "{said}");
    assert!(said.contains("in no feature yet"), "{said}");
    let view = features::view(root).unwrap();
    assert_eq!(view.features.len(), 2, "nothing was deleted");
    assert!(view.features[1].notes.is_empty() && view.features[1].places.is_empty());
    assert!(read(root, COMMANDS).contains("# Command Line"));
}

#[test]
fn a_list_that_cannot_be_read_stops_no_sync() {
    let dir = repo();
    let root = dir.path();
    saved(root);
    sync(root);
    let file = features_file(&root.join("obsidian"));
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replacen('{', "{ oops", 1)).unwrap();
    let report = sync(root);
    assert!(report.removed.is_empty(), "{report:?}");
    assert!(report.features_fault.unwrap().contains("features.json"));
    assert!(root.join("obsidian").join(TRADING).exists());
    let home = read(root, "_HOME.md");
    assert!(home.contains("What it does\n\n- [[Features/Trading (feature)|Trading]]"));
    assert!(sync(root).written.is_empty());
    let view = features::view(root).unwrap();
    assert!(!view.listed && view.fault.is_some() && !view.packages.is_empty());

    // Without the file the notes go: they say nothing of their own.
    fs::remove_file(&file).unwrap();
    let report = sync(root);
    assert_eq!(report.removed, [COMMANDS, TRADING]);
}

#[test]
fn the_index_knows_the_feature_of_a_file() {
    cl_wiki::semantic::configure(&cl_core::settings::Resolved::from_parts(
        &Default::default(),
        |_| None,
    ));
    let dir = repo();
    let root = dir.path();
    let data = tempfile::tempdir().unwrap();
    saved(root);
    service::update_in(data.path(), root).unwrap();
    let index = service::open_index_in(data.path(), root).unwrap();
    let overview = cl_wiki::query::overview(root, &index).unwrap();
    let names: Vec<&str> = overview.features.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Trading", "Command Line"]);
    assert_eq!(overview.not_placed, 0);
    let context = cl_wiki::query::context(root, &index, "crates/engine/src/pricing.rs").unwrap();
    let cl_wiki::query::Context::File(file) = context else {
        panic!("not a file")
    };
    assert!(
        file.features.contains(&"Trading, Prices".to_string()),
        "{:?}",
        file.features
    );

    let brief = features::brief(root, &index, None).unwrap();
    assert_eq!(brief.base, base(root));
    assert!(brief.present.is_some() && !brief.edited);
    assert_eq!(brief.packages[0].folder, "01-Core/engine");
    let inner = features::brief(root, &index, Some("01-Core/engine/")).unwrap();
    assert!(
        inner
            .folder_notes
            .iter()
            .any(|n| n.path == "01-Core/engine/Price.md" && n.says == "A price in integer ticks.")
    );
    assert!(features::brief(root, &index, Some("01-Core/nowhere")).is_err());
}
