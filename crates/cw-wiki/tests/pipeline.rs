//! End-to-end tests of the generation pipeline on a small fixture repository.

use std::fs;
use std::path::Path;

use cw_parse::scan_repo;
use cw_vault::{Origin, ProposalStatus, VaultMeta, proposal};
use cw_wiki::{Report, analyze, generate};

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join(rel)).unwrap()
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(
        r,
        "crates/engine/Cargo.toml",
        "[package]\nname = \"engine\"\ndescription = \"Order matching engine\"\n",
    );
    write(
        r,
        "crates/engine/src/lib.rs",
        "//! Order matching engine.\npub mod book;\npub mod pricing;\n",
    );
    write(
        r,
        "crates/engine/src/book.rs",
        "//! The order book. Orders rest here until matched.\nuse crate::pricing::Price;\n\n/// Holds resting orders, best price first.\npub struct OrderBook { best: Price }\n\nimpl OrderBook {\n    /// Create an empty book.\n    pub fn new() -> Self { Self { best: Price::zero() } }\n    /// Insert an order at `price`.\n    pub fn insert(&mut self, price: Price) { self.best = price; }\n    /// Best resting price.\n    pub fn best(&self) -> Price { self.best }\n}\n",
    );
    write(
        r,
        "crates/engine/src/pricing.rs",
        "//! Price arithmetic.\n\n/// A price in integer ticks.\n#[derive(Clone, Copy)]\npub struct Price(pub u64);\n\nimpl Price {\n    /// The zero price.\n    pub fn zero() -> Self { Price(0) }\n}\n",
    );
    write(
        r,
        "crates/cli/Cargo.toml",
        "[package]\nname = \"cli\"\n[dependencies]\nengine = { path = \"../engine\" }\n",
    );
    write(
        r,
        "crates/cli/src/main.rs",
        "use engine::book::OrderBook;\nuse engine::pricing::Price;\n\nfn main() {\n    let mut book = OrderBook::new();\n    book.insert(Price::zero());\n    let _ = book.best();\n}\n",
    );
    dir
}

fn run(root: &Path) -> Report {
    let facts = scan_repo(root).unwrap();
    let metrics = analyze(&facts);
    generate(root, &facts, &metrics, Some("commit-1".into())).unwrap()
}

#[test]
fn first_run_writes_a_linked_vault() {
    let dir = fixture();
    let report = run(dir.path());
    assert!(report.written.len() >= 10, "{report:?}");
    assert_eq!(report.link_rate, 1.0);
    assert!(report.proposed.is_empty() && report.removed.is_empty());

    let vault = dir.path().join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(home.contains("tags: [moc, home]"));
    assert!(home.contains("## 🧭 Start here — Architecture flows"));
    assert!(home.contains("[[Crate Dependency Flow]]"));

    let book = read(&vault, "01-Core/engine/OrderBook.md");
    assert!(book.starts_with("---\ntags: [core, engine]\n---\n\n# OrderBook\n\n> Holds resting orders, best price first.\n"));
    assert!(book.contains("- `crates/engine/src/book.rs` — definition of `OrderBook`"));
    assert!(book.contains("- [[Price]] — uses"));
    assert!(book.contains("## See also\n\n- [[_index]]\n- [[Book Module]]"));

    let flow = read(&vault, "00-Architecture/Crate Dependency Flow.md");
    assert!(flow.contains("```mermaid\nflowchart LR"));

    let meta = VaultMeta::load(&vault).unwrap();
    assert_eq!(
        meta.manifest.last_indexed_commit.as_deref(),
        Some("commit-1")
    );
    assert!(vault.join(".codewiki/registry.json").exists());
    assert!(
        !book.contains("codewiki"),
        "machine metadata stays out of notes"
    );
}

#[test]
fn the_report_breaks_the_lint_warnings_down_by_rule() {
    let dir = fixture();
    let report = run(dir.path());
    assert!(report.lint_warnings > 0, "{report:?}");
    let total: usize = report.lint_rules.iter().map(|r| r.count).sum();
    assert_eq!(total, report.lint_warnings, "{report:?}");
    for rule in &report.lint_rules {
        assert!(!rule.rule.is_empty());
        assert!(!rule.notes.is_empty() && rule.notes.len() <= 5, "{rule:?}");
        assert!(
            rule.notes.iter().all(|n| n.ends_with(".md")),
            "paths of notes: {rule:?}"
        );
    }
    // A report written before the breakdown still reads.
    let mut old = serde_json::to_value(&report).unwrap();
    old.as_object_mut().unwrap().remove("lint_rules");
    let old: Report = serde_json::from_value(old).unwrap();
    assert!(old.lint_rules.is_empty());
    assert_eq!(old.lint_warnings, report.lint_warnings);
}

#[test]
fn a_link_by_folder_path_opens_its_note() {
    let dir = fixture();
    run(dir.path());
    // The home note links a folder's map as `[[01-Core/engine/_index|engine/]]`:
    // a vault path without `.md`, as Obsidian writes it. Opening it said
    // "not found: note '01-Core/engine/_index'".
    let map = cw_wiki::query::read_note(dir.path(), "01-Core/engine/_index").unwrap();
    assert_eq!(map.info.path, "01-Core/engine/_index.md");
    // The whole path and a bare name still open their notes.
    let whole = cw_wiki::query::read_note(dir.path(), "01-Core/engine/_index.md").unwrap();
    assert_eq!(whole.info.path, "01-Core/engine/_index.md");
    let named = cw_wiki::query::read_note(dir.path(), "OrderBook").unwrap();
    assert_eq!(named.info.path, "01-Core/engine/OrderBook.md");
    // A path to no note is still not found.
    assert!(cw_wiki::query::read_note(dir.path(), "01-Core/engine/Nothing").is_err());
}

#[test]
fn a_listed_note_whose_file_is_gone_is_not_found() {
    let dir = fixture();
    run(dir.path());
    let file = dir.path().join("obsidian/01-Core/engine/OrderBook.md");
    std::fs::remove_file(&file).unwrap();
    // The entry stays until the next sync, and the list still shows it.
    let listed = cw_wiki::query::list_notes(dir.path()).unwrap();
    assert!(
        listed
            .iter()
            .any(|n| n.path == "01-Core/engine/OrderBook.md")
    );
    let error = cw_wiki::query::read_note(dir.path(), "OrderBook").unwrap_err();
    assert!(matches!(error, cw_core::Error::NotFound(_)), "{error}");
    assert!(error.to_string().contains("OrderBook.md"), "{error}");
}

#[test]
fn second_run_changes_nothing() {
    let dir = fixture();
    let first = run(dir.path());
    let second = run(dir.path());
    assert!(second.written.is_empty(), "{:?}", second.written);
    assert_eq!(second.kept, first.written.len());
}

#[test]
fn source_change_regenerates_only_affected_notes() {
    let dir = fixture();
    run(dir.path());
    let pricing = read(dir.path(), "crates/engine/src/pricing.rs").replace(
        "A price in integer ticks.",
        "A price in integer ticks of one cent.",
    );
    write(dir.path(), "crates/engine/src/pricing.rs", &pricing);
    let report = run(dir.path());
    assert!(
        report.written.iter().any(|p| p.ends_with("Price.md")),
        "{:?}",
        report.written
    );
    assert!(
        !report
            .written
            .iter()
            .any(|p| p.ends_with("OrderBook.md") || p.ends_with("_HOME.md")),
        "{:?}",
        report.written
    );
    assert!(read(dir.path(), "obsidian/01-Core/engine/Price.md").contains("one cent"));
}

#[test]
fn human_edited_notes_get_a_proposal_not_an_overwrite() {
    let dir = fixture();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    let note = "01-Core/engine/Price.md";
    let edited = read(&vault, note) + "\n## Gotchas\n\n- Ticks are **never** negative.\n";
    write(&vault, note, &edited);

    // Editing alone raises nothing.
    let quiet = run(dir.path());
    assert!(quiet.proposed.is_empty() && !quiet.written.iter().any(|p| p == note));

    let pricing = read(dir.path(), "crates/engine/src/pricing.rs").replace(
        "A price in integer ticks.",
        "A price in integer ticks of one cent.",
    );
    write(dir.path(), "crates/engine/src/pricing.rs", &pricing);
    let report = run(dir.path());
    assert_eq!(report.proposed, [note]);
    assert_eq!(read(&vault, note), edited, "the edited note is untouched");

    let pending = proposal::list(&vault).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].status, ProposalStatus::Pending);
    assert!(
        proposal::patch_text(&vault, &pending[0].id)
            .unwrap()
            .contains("one cent")
    );

    // Running again does not duplicate the proposal.
    run(dir.path());
    assert_eq!(proposal::list(&vault).unwrap().len(), 1);

    // Rejecting records the input so the same change is not proposed again.
    let rejected = proposal::reject(&vault, &pending[0].id).unwrap();
    let mut meta = VaultMeta::load(&vault).unwrap();
    meta.notes
        .get_mut(&rejected.note_id)
        .unwrap()
        .rejected_inputs
        .push(rejected.input_hash);
    meta.save(&vault).unwrap();
    let after = run(dir.path());
    assert!(after.proposed.is_empty(), "{:?}", after.proposed);
    assert_eq!(read(&vault, note), edited);
}

#[test]
fn existing_vault_is_adopted_without_changes() {
    let dir = fixture();
    let vault = dir.path().join("obsidian");
    let home = "---\ntags: [moc, home]\n---\n\n# My Vault\n\nHand written.\n";
    let book = "---\ntags: [backend]\n---\n\n# Order Book\n\n> My own description.\n\n## Source\n\n- `crates/engine/src/book.rs` — primary implementation\n\n## See also\n\n- [[_index]]\n";
    write(&vault, "_HOME.md", home);
    write(&vault, "01-Backend/Order Book.md", book);

    let report = run(dir.path());
    assert_eq!(report.adopted.len(), 2);
    assert_eq!(read(&vault, "_HOME.md"), home);
    assert_eq!(read(&vault, "01-Backend/Order Book.md"), book);
    assert!(
        report.proposed.is_empty(),
        "first contact raises no proposals"
    );

    // The file the adopted note covers gets no generated module or type note.
    assert!(!vault.join("01-Core/engine/OrderBook.md").exists());
    assert!(!vault.join("01-Core/engine/Book Module.md").exists());
    // Uncovered code is still documented, and links reach the adopted note.
    let price = read(&vault, "01-Core/engine/Price.md");
    assert!(price.contains("[[Order Book]]"), "{price}");

    let meta = VaultMeta::load(&vault).unwrap();
    let adopted = meta.by_path("01-Backend/Order Book.md").unwrap();
    assert_eq!(adopted.origin, Origin::Adopted);
    assert_eq!(adopted.sources[0].path, "crates/engine/src/book.rs");
    assert_eq!(meta.by_path("_HOME.md").unwrap().origin, Origin::Adopted);

    // A later change to the home map arrives as a proposal.
    write(
        dir.path(),
        "crates/engine/src/lib.rs",
        "//! Order matching engine, second edition.\npub mod book;\npub mod pricing;\n",
    );
    write(
        dir.path(),
        "crates/engine/Cargo.toml",
        "[package]\nname = \"engine\"\ndescription = \"Order matching engine, second edition\"\n",
    );
    let later = run(dir.path());
    assert!(later.proposed.iter().any(|p| p == "_HOME.md"), "{later:?}");
    assert_eq!(read(&vault, "_HOME.md"), home);
}

#[test]
fn a_type_that_moves_between_crates_keeps_the_vault_consistent() {
    let dir = fixture();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    assert!(vault.join("01-Core/engine/Price.md").exists());

    // Move `Price` from the engine crate into a new crate.
    write(
        dir.path(),
        "crates/money/Cargo.toml",
        "[package]\nname = \"money\"\n",
    );
    write(
        dir.path(),
        "crates/money/src/lib.rs",
        "//! Money types.\n\n/// A price in integer ticks.\n#[derive(Clone, Copy)]\npub struct Price(pub u64);\n\nimpl Price {\n    /// The zero price.\n    pub fn zero() -> Self { Price(0) }\n}\n",
    );
    fs::remove_file(dir.path().join("crates/engine/src/pricing.rs")).unwrap();
    write(
        dir.path(),
        "crates/engine/src/lib.rs",
        "//! Order matching engine.\npub mod book;\n",
    );
    write(
        dir.path(),
        "crates/engine/src/book.rs",
        "//! The order book.\n\n/// Holds resting orders.\npub struct OrderBook;\n",
    );
    write(dir.path(), "crates/cli/src/main.rs", "fn main() {}\n");

    let moved = run(dir.path());
    assert!(
        !vault.join("01-Core/engine/Price.md").exists(),
        "the old note is removed, not orphaned: {moved:?}"
    );
    assert_eq!(
        moved.link_rate, 1.0,
        "no note links to one this run deleted"
    );
    // Every later run must succeed and settle.
    let again = run(dir.path());
    assert!(
        again.written.is_empty(),
        "one run is enough: {:?}",
        again.written
    );
    assert!(
        again.skipped.is_empty() && again.adopted.is_empty(),
        "{again:?}"
    );
    let settled = run(dir.path());
    assert!(settled.written.is_empty(), "{:?}", settled.written);
    let notes: Vec<String> = VaultMeta::load(&vault)
        .unwrap()
        .notes
        .values()
        .filter(|e| e.path.contains("Price"))
        .map(|e| e.path.clone())
        .collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    // Under its plain name: the old note gave it up in the same run.
    assert_eq!(notes[0], MOVED_PRICE);
}

/// Move `Price` out of the engine crate into a new crate `money`, as the
/// only type of that name.
fn move_price_to_money(root: &Path) {
    write(
        root,
        "crates/money/Cargo.toml",
        "[package]\nname = \"money\"\n",
    );
    write(
        root,
        "crates/money/src/lib.rs",
        "//! Money types.\n\n/// A price in integer ticks.\n#[derive(Clone, Copy)]\npub struct Price(pub u64);\n\nimpl Price {\n    /// The zero price.\n    pub fn zero() -> Self { Price(0) }\n}\n",
    );
    remove_pricing(root);
}

const MOVED_PRICE: &str = "01-Core/money/Price.md";

#[test]
fn an_explanation_follows_its_subject_to_a_new_place() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    move_price_to_money(dir.path());

    let report = run(dir.path());
    assert_eq!(
        report.moved,
        [cw_wiki::Moved {
            from: PRICE.into(),
            to: MOVED_PRICE.into()
        }],
        "{report:?}"
    );
    assert!(report.possible_moves.is_empty() && report.kept_gone.is_empty());
    assert!(!report.removed.iter().any(|p| p == PRICE), "{report:?}");
    assert!(!vault.join(PRICE).exists());
    assert!(!vault.join("01-Core/engine/Price.openui").exists());

    // One note about the type, under its plain name, with the agent's
    // words and its picture.
    let note = read(&vault, MOVED_PRICE);
    assert!(
        note.contains(PRICE_WORKS) && note.contains(PRICE_GOTCHA),
        "{note}"
    );
    assert!(vault.join("01-Core/money/Price.openui").exists());
    let entry = entry_of(dir.path(), MOVED_PRICE);
    assert_eq!(entry.id, "type:money::Price");
    assert!(entry.explained.is_some());
    assert_eq!(
        entry.illustration.as_deref(),
        Some("01-Core/money/Price.openui")
    );
    // An agent must look again: the code around it changed.
    assert_eq!(report.behind, [MOVED_PRICE]);
    assert!(
        entry
            .behind
            .iter()
            .any(|line| line == "its subject moved from `crates/engine/src/pricing.rs`"),
        "{:?}",
        entry.behind
    );
    assert_eq!(report.link_rate, 1.0);

    // The next run changes nothing and keeps the reason.
    let again = run(dir.path());
    assert!(
        again.written.is_empty() && again.merged.is_empty() && again.moved.is_empty(),
        "{again:?}"
    );
    assert_eq!(entry_of(dir.path(), MOVED_PRICE).behind, entry.behind);
    assert_eq!(read(&vault, MOVED_PRICE), note);
}

#[test]
fn a_move_with_two_possible_ends_carries_nothing() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    let before = read(&vault, PRICE);
    move_price_to_money(dir.path());
    // A second new type of the same name: which one is the old `Price`?
    write(
        dir.path(),
        "crates/cash/Cargo.toml",
        "[package]\nname = \"cash\"\n",
    );
    write(
        dir.path(),
        "crates/cash/src/lib.rs",
        "//! Cash types.\n\n/// A price in coins.\npub struct Price(pub u32);\n",
    );

    let report = run(dir.path());
    assert!(report.moved.is_empty(), "{report:?}");
    assert_eq!(report.possible_moves, [PRICE], "{report:?}");
    // The old note is a note of something gone, and is treated as one.
    assert_eq!(kept_gone(&report), [(PRICE, cw_vault::Gone::Unsaved)]);
    assert_eq!(read(&vault, PRICE), before);
    let meta = VaultMeta::load(&vault).unwrap();
    for id in ["type:money::Price", "type:cash::Price"] {
        let entry = meta.notes.get(id).unwrap_or_else(|| panic!("no {id}"));
        assert_eq!(entry.explained, None, "{id} starts unexplained");
    }
    // The kept note still links the module note that went, and cannot be
    // changed safely: it is no part of the live wiki, whose links all hold.
    assert!(read(&vault, PRICE).contains("[[Pricing Module]]"));
    assert_eq!(report.link_rate, 1.0);
}

#[test]
fn git_names_the_end_of_a_move_among_several() {
    let dir = committed_with_written_work();
    let root = dir.path();
    let vault = root.join("obsidian");
    // The file moves into a new crate, and another crate gets a type of
    // the same name.
    write(
        root,
        "crates/money/Cargo.toml",
        "[package]\nname = \"money\"\n",
    );
    write(
        root,
        "crates/money/src/lib.rs",
        "//! Money types.\npub mod pricing;\n",
    );
    git(
        root,
        &[
            "mv",
            "crates/engine/src/pricing.rs",
            "crates/money/src/pricing.rs",
        ],
    );
    write(
        root,
        "crates/engine/src/lib.rs",
        "//! Order matching engine.\npub mod book;\n",
    );
    write(
        root,
        "crates/engine/src/book.rs",
        "//! The order book.\n\n/// Holds resting orders.\npub struct OrderBook;\n",
    );
    write(root, "crates/cli/src/main.rs", "fn main() {}\n");
    write(
        root,
        "crates/cash/Cargo.toml",
        "[package]\nname = \"cash\"\n",
    );
    write(
        root,
        "crates/cash/src/lib.rs",
        "//! Cash types.\n\n/// A price in coins.\npub struct Price(pub u32);\n",
    );
    commit_all(root, "move pricing to money");

    let report = run(root);
    let meta = VaultMeta::load(&vault).unwrap();
    let moved = meta
        .notes
        .get("type:money::pricing::Price")
        .expect("the moved type has a note");
    assert!(moved.explained.is_some(), "{report:?}");
    assert!(read(&vault, &moved.path).contains(PRICE_WORKS));
    assert_eq!(meta.notes["type:cash::Price"].explained, None);
    assert!(report.possible_moves.is_empty(), "{report:?}");
    // The module note its owner edited moved with the file as well.
    let module = meta
        .notes
        .get("mod:money::pricing")
        .expect("the moved module has a note");
    assert!(read(&vault, &module.path).contains("My note."));
    assert_eq!(report.link_rate, 1.0);
}

/// A note that moves must not take a name another note owns. The deeper
/// `pricing` module got `Pricing Module (mui)` from the registry; at the
/// crate's top its planned name is the plain `Pricing Module`, which the
/// engine's own note has. Before the fix the sync failed with "note name
/// 'pricing module' is used by both ...".
#[test]
fn a_moved_note_keeps_a_name_that_is_unique_in_the_vault() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    write(
        root,
        "crates/engine/src/lib.rs",
        "//! Order matching engine.
pub mod book;
pub mod zui;
pub mod pricing;
",
    );
    write(
        root,
        "crates/engine/src/zui.rs",
        "//! Screens.
pub mod pricing;
",
    );
    write(
        root,
        "crates/engine/src/zui/pricing.rs",
        "//! Price labels.

/// Format a tick count.
pub fn label(ticks: u64) -> String { ticks.to_string() }
",
    );
    run(root);
    let deep = "01-Core/engine/zui/Pricing Module (zui).md";
    let own = "01-Core/engine/Pricing Module.md";
    assert!(vault.join(deep).exists() && vault.join(own).exists());
    git(root, &["init", "-q", "-b", "main"]);
    commit_all(root, "code and wiki");
    let other = read(&vault, own);

    // The deeper module's file moves into a new crate, where its note would
    // be planned as `Pricing Module` again.
    write(
        root,
        "crates/money/Cargo.toml",
        "[package]
name = \"money\"
",
    );
    write(
        root,
        "crates/money/src/lib.rs",
        "//! Money.
pub mod pricing;
",
    );
    git(
        root,
        &[
            "mv",
            "crates/engine/src/zui/pricing.rs",
            "crates/money/src/pricing.rs",
        ],
    );
    write(
        root,
        "crates/engine/src/zui.rs",
        "//! Screens.
",
    );
    commit_all(root, "move the labels to money");

    let report = run(root);
    let kept = "01-Core/money/Pricing Module (zui).md";
    assert_eq!(
        report.moved,
        [cw_wiki::Moved {
            from: deep.into(),
            to: kept.into()
        }],
        "{report:?}"
    );
    assert!(vault.join(kept).exists() && !vault.join(deep).exists());
    assert_eq!(entry_of(root, kept).id, "mod:money::pricing");
    assert_eq!(read(&vault, own), other);
    assert!(!vault.join("01-Core/money/Pricing Module.md").exists());

    let again = run(root);
    assert!(
        again.written.is_empty() && again.moved.is_empty() && again.removed.is_empty(),
        "{again:?}"
    );
}

fn hand_note(title: &str, body: &str) -> String {
    format!("---\ntags: [notes]\n---\n\n# {title}\n\n> Mine.\n\n{body}\n")
}

const OLD_SERVICE: &str = "06-Notes/Old Service.md";
const TEXT_ONLY: &str = "06-Notes/Text Only.md";
const MIXED: &str = "06-Notes/Mixed.md";
const GLOSSARY: &str = "06-Notes/Glossary.md";
const MOVED_NOTE: &str = "06-Notes/Moved Tool.md";

/// The fixture as a git repository with five notes its owner wrote by hand
/// about files under `legacy/`, a first run done and everything committed.
fn hand_written() -> tempfile::TempDir {
    let dir = fixture();
    let r = dir.path();
    for file in ["service", "util", "moved"] {
        write(
            r,
            &format!("legacy/{file}.cfg"),
            &format!("# the {file} settings\nname = {file}\nmode = old\nretries = 3\n"),
        );
    }
    let vault = r.join("obsidian");
    write(
        &vault,
        OLD_SERVICE,
        &hand_note(
            "Old Service",
            "## Source\n\n- `legacy/service.cfg`\n\nIt also reads `legacy/util.cfg`.",
        ),
    );
    write(
        &vault,
        TEXT_ONLY,
        &hand_note("Text Only", "The helpers live in `legacy/util.cfg`."),
    );
    write(
        &vault,
        MIXED,
        &hand_note(
            "Mixed",
            "Old settings in `legacy/service.cfg`, the book in `crates/engine/src/book.rs`.",
        ),
    );
    write(
        &vault,
        GLOSSARY,
        &hand_note("Glossary", "A `tick` is the smallest step of a price."),
    );
    write(
        &vault,
        MOVED_NOTE,
        &hand_note("Moved Tool", "## Source\n\n- `legacy/moved.cfg`"),
    );
    run(r);
    git(r, &["init", "-q", "-b", "main"]);
    commit_all(r, "code and wiki");
    dir
}

/// Delete two of the legacy files and move the third.
fn retire_legacy(root: &Path) {
    fs::remove_file(root.join("legacy/service.cfg")).unwrap();
    fs::remove_file(root.join("legacy/util.cfg")).unwrap();
    fs::create_dir_all(root.join("tools")).unwrap();
    git(root, &["mv", "legacy/moved.cfg", "tools/moved.cfg"]);
}

fn retire_proposals(vault: &Path) -> Vec<proposal::Proposal> {
    proposal::list(vault)
        .unwrap()
        .into_iter()
        .filter(|p| p.kind == cw_vault::ProposalKind::Retire)
        .collect()
}

#[test]
fn hand_written_notes_about_deleted_code_wait_in_one_retire_proposal() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    let before: Vec<String> = [OLD_SERVICE, TEXT_ONLY, MIXED, GLOSSARY]
        .iter()
        .map(|note| read(&vault, note))
        .collect();
    retire_legacy(r);

    // Not committed yet: the files may come back. Until the commit git
    // does not call the third file moved either.
    let report = run(r);
    assert_eq!(
        kept_gone(&report),
        [
            (MOVED_NOTE, cw_vault::Gone::Uncommitted),
            (OLD_SERVICE, cw_vault::Gone::Uncommitted),
            (TEXT_ONLY, cw_vault::Gone::Uncommitted)
        ],
        "{report:?}"
    );
    assert!(report.retire.is_empty() && retire_proposals(&vault).is_empty());

    commit_all(r, "retire legacy");
    let report = run(r);
    assert_eq!(report.retire, [OLD_SERVICE, TEXT_ONLY], "{report:?}");
    assert!(report.removed.is_empty(), "nothing is deleted: {report:?}");
    assert_eq!(report.partly_gone, [MIXED]);
    assert!(report.kept_gone.is_empty(), "{report:?}");
    // The notes are as they were, and marked.
    for (note, text) in [OLD_SERVICE, TEXT_ONLY, MIXED, GLOSSARY]
        .iter()
        .zip(&before)
    {
        assert_eq!(&read(&vault, note), text, "{note}");
    }
    assert_eq!(entry_of(r, OLD_SERVICE).gone, Some(cw_vault::Gone::Pending));
    assert_eq!(entry_of(r, TEXT_ONLY).gone, Some(cw_vault::Gone::Pending));
    assert_eq!(entry_of(r, MIXED).gone, None);
    assert_eq!(entry_of(r, GLOSSARY).gone, None);
    assert_eq!(
        entry_of(r, OLD_SERVICE).cited,
        ["legacy/service.cfg", "legacy/util.cfg"]
    );
    // A path named only in the text counts, with no `Source` section.
    assert_eq!(entry_of(r, TEXT_ONLY).cited, ["legacy/util.cfg"]);
    assert!(entry_of(r, GLOSSARY).cited.is_empty());

    let pending = retire_proposals(&vault);
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].status, ProposalStatus::Pending);
    let listed: Vec<(&str, &[String])> = pending[0]
        .retire
        .iter()
        .map(|n| (n.path.as_str(), n.cited.as_slice()))
        .collect();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].0, OLD_SERVICE);
    assert_eq!(listed[0].1, ["legacy/service.cfg", "legacy/util.cfg"]);
    assert_eq!(listed[1].0, TEXT_ONLY);

    // The run says so in words, the same for every program that shows them.
    assert!(
        report.summary.iter().any(|line| line.starts_with(
            "2 notes written by hand name only files that are gone: `06-Notes/Old Service.md`, `06-Notes/Text Only.md`. None was deleted."
        )),
        "{:?}",
        report.summary
    );
    assert!(
        report.summary.iter().any(|line| line.starts_with(
            "1 note written by hand name files that are gone beside files that exist"
        )),
        "{:?}",
        report.summary
    );
    // Notes that wait to be retired are no notes of the wiki.
    let meta = VaultMeta::load(&vault).unwrap();
    assert_eq!(report.notes_total, meta.notes.len() - 2);

    // The next run finds the same and leaves the proposal alone.
    let again = run(r);
    assert_eq!(again.retire, [OLD_SERVICE, TEXT_ONLY]);
    assert_eq!(retire_proposals(&vault), pending);
}

const PLACEHOLDER: &str = "06-Notes/Placeholder.md";
const LIVE_PLACEHOLDER: &str = "06-Notes/Live Placeholder.md";
const ONLY_LINKS: &str = "06-Notes/Only Links.md";
const MIXED_LINKS: &str = "06-Notes/Mixed Links.md";
const MAP_LINKS: &str = "06-Notes/Map Links.md";
const PLAIN: &str = "06-Notes/Plain.md";

/// Notes written by hand that name no path git ever held, or no path at
/// all, in a repository with a folder `frontend/` that git holds, a first
/// run done and everything committed.
fn hand_written_without_known_paths() -> tempfile::TempDir {
    let dir = fixture();
    let r = dir.path();
    write(
        r,
        "frontend/src/store/real.ts",
        "export const real = 1;
",
    );
    write(
        r,
        "frontend/main.ts",
        "import './src/store/real';
",
    );
    let vault = r.join("obsidian");
    write(
        &vault,
        PLACEHOLDER,
        &hand_note(
            "Placeholder",
            "The state lives in `frontend/src/store/xxxStore.ts`.",
        ),
    );
    write(
        &vault,
        LIVE_PLACEHOLDER,
        &hand_note(
            "Live Placeholder",
            "A new file goes into `crates/engine/src/xxx.rs`.",
        ),
    );
    write(
        &vault,
        ONLY_LINKS,
        &hand_note(
            "Only Links",
            "See [[Sidecar Binary]], [[Tauri v2]] and [[Backend Port 7000 vs 7001]].",
        ),
    );
    write(
        &vault,
        MIXED_LINKS,
        &hand_note("Mixed Links", "See [[Sidecar Binary]] and [[Plain]]."),
    );
    write(
        &vault,
        MAP_LINKS,
        &hand_note("Map Links", "Back to [[_HOME]] and [[_index]]."),
    );
    write(
        &vault,
        PLAIN,
        &hand_note("Plain", "Words, and no file named."),
    );
    run(r);
    git(r, &["init", "-q", "-b", "main"]);
    commit_all(r, "code and wiki");
    dir
}

#[test]
fn a_note_about_a_placeholder_in_a_folder_that_is_gone_waits_to_be_retired() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    let vault = r.join("obsidian");
    fs::remove_dir_all(r.join("frontend")).unwrap();
    commit_all(r, "drop the frontend");
    let report = run(r);
    assert!(report.retire.iter().any(|p| p == PLACEHOLDER), "{report:?}");
    assert!(!report.retire.iter().any(|p| p == LIVE_PLACEHOLDER));
    assert_eq!(entry_of(r, PLACEHOLDER).gone, Some(cw_vault::Gone::Pending));
    // Nothing is deleted.
    assert!(vault.join(PLACEHOLDER).exists());
    let pending = retire_proposals(&vault);
    let note = pending[0]
        .retire
        .iter()
        .find(|n| n.path == PLACEHOLDER)
        .expect("the note is in the proposal");
    assert!(note.cited.is_empty(), "git never held the file");
    assert_eq!(
        note.inferred,
        [cw_vault::Inferred {
            path: "frontend/src/store/xxxStore.ts".into(),
            folder: "frontend/src/store".into()
        }]
    );
    let text = proposal::proposed_text(&vault, &pending[0].id).unwrap();
    assert!(
        text.contains("its folder `frontend/src/store/` is gone"),
        "{text}"
    );
    // A placeholder under a folder that is still there is not judged.
    assert_eq!(entry_of(r, LIVE_PLACEHOLDER).gone, None);
    assert!(report.unjudged.iter().any(|p| p == LIVE_PLACEHOLDER));
}

#[test]
fn a_placeholder_whose_folder_deletion_is_not_committed_waits() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    fs::remove_dir_all(r.join("frontend")).unwrap();
    let report = run(r);
    assert!(
        !report.retire.iter().any(|p| p == PLACEHOLDER),
        "{report:?}"
    );
    assert_eq!(entry_of(r, PLACEHOLDER).gone, None);
}

#[test]
fn a_note_whose_links_all_lead_nowhere_waits_to_be_retired() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    let vault = r.join("obsidian");
    let report = run(r);
    assert_eq!(report.retire, [ONLY_LINKS], "{report:?}");
    assert_eq!(entry_of(r, ONLY_LINKS).gone, Some(cw_vault::Gone::Pending));
    assert!(vault.join(ONLY_LINKS).exists(), "nothing is deleted");
    let pending = retire_proposals(&vault);
    let note = &pending[0].retire[0];
    assert_eq!(note.path, ONLY_LINKS);
    assert!(note.cited.is_empty() && note.inferred.is_empty());
    assert_eq!(
        note.links,
        ["Sidecar Binary", "Tauri v2", "Backend Port 7000 vs 7001"]
    );
    let text = proposal::proposed_text(&vault, &pending[0].id).unwrap();
    assert!(text.contains("[[Sidecar Binary]], [[Tauri v2]]"), "{text}");
    // Approving deletes it, as for any note of the proposal.
    cw_wiki::explanations::approve(r, &pending[0].id).unwrap();
    assert!(!vault.join(ONLY_LINKS).exists());
    // The note that linked to a missing note and to a live one stays.
    assert!(vault.join(MIXED_LINKS).exists());
}

#[test]
fn notes_with_a_live_link_or_no_judgeable_link_stay_unjudged() {
    let dir = hand_written_without_known_paths();
    let r = dir.path();
    let report = run(r);
    for note in [MIXED_LINKS, MAP_LINKS, PLAIN] {
        assert_eq!(entry_of(r, note).gone, None, "{note}");
        assert!(!report.retire.iter().any(|p| p == note), "{note}");
    }
    // A note that links to a map, and a note with no link, are not judged;
    // a note with one live link is judged by nothing either, and the run
    // says which notes it could not judge.
    for note in [MAP_LINKS, PLAIN, MIXED_LINKS, LIVE_PLACEHOLDER] {
        assert!(report.unjudged.iter().any(|p| p == note), "{note}");
    }
    let mut sorted = report.unjudged.clone();
    sorted.sort();
    assert_eq!(report.unjudged, sorted);
    assert!(
        report.summary.iter().any(|line| line
            .contains("written by hand name no file CodeWiki can check:")
            && line.contains("`06-Notes/Plain.md`")
            && line.ends_with("They stay as they are.")),
        "{:?}",
        report.summary
    );
}

#[test]
fn a_hand_written_note_follows_a_file_that_moved() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");

    let report = run(r);
    assert_eq!(report.repathed, [MOVED_NOTE], "{report:?}");
    assert!(!report.retire.iter().any(|p| p == MOVED_NOTE));
    let note = read(&vault, MOVED_NOTE);
    assert!(
        note.contains("- `tools/moved.cfg`") && !note.contains("legacy/moved.cfg"),
        "{note}"
    );
    let entry = entry_of(r, MOVED_NOTE);
    assert_eq!(entry.gone, None);
    assert_eq!(entry.cited, ["tools/moved.cfg"]);
    // It is its owner's note still, and the run settles.
    assert_eq!(entry.origin, Origin::Adopted);
    assert!(run(r).repathed.is_empty());
}

#[test]
fn approving_a_retire_proposal_deletes_all_but_the_notes_left_out() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let id = retire_proposals(&vault)[0].id.clone();

    let done = cw_wiki::explanations::approve_keeping(r, &id, &[TEXT_ONLY.to_string()]).unwrap();
    assert_eq!(done.status, ProposalStatus::Approved);
    assert!(!vault.join(OLD_SERVICE).exists());
    assert!(
        VaultMeta::load(&vault)
            .unwrap()
            .by_path(OLD_SERVICE)
            .is_none()
    );
    // The one left out stays, as history, and is never proposed again.
    assert!(vault.join(TEXT_ONLY).exists());
    assert_eq!(entry_of(r, TEXT_ONLY).gone, Some(cw_vault::Gone::History));
    let report = run(r);
    assert!(
        report.retire.is_empty() && report.kept_gone.is_empty(),
        "{report:?}"
    );
    assert_eq!(entry_of(r, TEXT_ONLY).gone, Some(cw_vault::Gone::History));
    assert_eq!(
        retire_proposals(&vault)
            .iter()
            .filter(|p| p.status == ProposalStatus::Pending)
            .count(),
        0
    );
    // A second decision on it is refused.
    assert!(cw_wiki::explanations::approve(r, &id).is_err());
}

/// A sync's, an agent's and a retire proposal wait; one call approves all
/// of them and records who decided.
#[test]
fn approving_what_waits_decides_a_sync_an_agent_and_a_retire_proposal() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let retire_id = retire_proposals(&vault)[0].id.clone();
    let sync = proposal::create(
        &vault,
        "extra-sync",
        "01-Core/ExtraSync.md",
        "",
        "# Sync\n",
        "inputhash0001",
        "code changed",
    )
    .unwrap();
    let agent = proposal::create_agent(
        &vault,
        "extra-agent",
        "01-Core/ExtraAgent.md",
        "",
        "# Agent\n",
        "explained",
        cw_vault::Offer {
            explained: cw_vault::Explained {
                sections: vec!["How it works".into()],
                sources: Vec::new(),
                commit: None,
            },
            model: Some("a model".into()),
            pictures: String::new(),
        },
    )
    .unwrap();
    // A hold does not keep it from the approval of everything.
    cw_wiki::explanations::hold(
        r,
        &sync.id,
        cw_vault::Held::now("auto review (a model)", "cannot check it"),
    )
    .unwrap();
    let waiting = proposal::pending_ids(&vault).unwrap();
    for id in [&retire_id, &sync.id, &agent.id] {
        assert!(waiting.contains(id), "{waiting:?}");
    }

    let done = cw_wiki::explanations::approve_waiting(r, "approve everything");
    let mut decided: Vec<&str> = done.iter().map(|d| d.id.as_str()).collect();
    decided.sort_unstable();
    assert_eq!(
        decided,
        waiting.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(done.iter().all(|d| d.ok), "{done:?}");
    assert!(proposal::pending_ids(&vault).unwrap().is_empty());
    for id in &waiting {
        let found = proposal::get(&vault, id).unwrap();
        assert_eq!(found.status, ProposalStatus::Approved, "{id}");
        assert_eq!(found.decided_by.as_deref(), Some("approve everything"));
    }
    assert!(
        proposal::get(&vault, &sync.id)
            .unwrap()
            .held
            .is_some_and(|held| held.reason == "cannot check it"),
        "the hold stays on record"
    );
    assert_eq!(read(&vault, "01-Core/ExtraSync.md"), "# Sync\n");
    assert_eq!(read(&vault, "01-Core/ExtraAgent.md"), "# Agent\n");
    // The retire proposal went with all its notes: none was left out.
    assert!(!vault.join(OLD_SERVICE).exists());
    assert!(!vault.join(TEXT_ONLY).exists());
    // Nothing waits any more.
    assert!(cw_wiki::explanations::approve_waiting(r, "approve everything").is_empty());
}

#[test]
fn a_batch_decision_by_a_reviewer_records_who_decided() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    let first = proposal::create(
        &vault,
        "n1",
        "01-Core/N1.md",
        "",
        "# N1\n",
        "hash000000001",
        "r",
    )
    .unwrap();
    let second = proposal::create(
        &vault,
        "n2",
        "01-Core/N2.md",
        "",
        "# N2\n",
        "hash000000002",
        "r",
    )
    .unwrap();
    let by = "auto review (a model)";
    let ids = [first.id.clone()];
    let done = cw_wiki::explanations::decide_all_by(
        r,
        cw_wiki::explanations::Decision::Reject,
        &ids,
        Some(by),
    );
    assert!(done[0].ok, "{done:?}");
    let found = proposal::get(&vault, &first.id).unwrap();
    assert_eq!(found.status, ProposalStatus::Rejected);
    assert_eq!(found.decided_by.as_deref(), Some(by));
    // The plain batch is a person's decision.
    let ids = [second.id.clone()];
    cw_wiki::explanations::decide_all(r, cw_wiki::explanations::Decision::Approve, &ids);
    assert_eq!(proposal::get(&vault, &second.id).unwrap().decided_by, None);
}

#[test]
fn rejecting_a_retire_proposal_keeps_every_note_as_history() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let id = retire_proposals(&vault)[0].id.clone();

    let done = cw_wiki::explanations::reject(r, &id).unwrap();
    assert_eq!(done.status, ProposalStatus::Rejected);
    for note in [OLD_SERVICE, TEXT_ONLY] {
        assert!(vault.join(note).exists());
        assert_eq!(entry_of(r, note).gone, Some(cw_vault::Gone::History));
    }
    let report = run(r);
    assert!(report.retire.is_empty(), "{report:?}");
    assert_eq!(retire_proposals(&vault).len(), 1, "only the rejected one");
}

#[test]
fn a_note_changed_after_the_proposal_is_not_deleted_by_it() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    let id = retire_proposals(&vault)[0].id.clone();
    // The owner writes in one of the notes before deciding.
    let edited = read(&vault, OLD_SERVICE) + "\nKeep this thought.\n";
    write(&vault, OLD_SERVICE, &edited);

    cw_wiki::explanations::approve(r, &id).unwrap();
    assert_eq!(read(&vault, OLD_SERVICE), edited);
    assert!(!vault.join(TEXT_ONLY).exists());
    // It is still a note about nothing, but git does not hold it now.
    let report = run(r);
    assert_eq!(kept_gone(&report), [(OLD_SERVICE, cw_vault::Gone::Unsaved)]);
}

#[test]
fn a_file_that_comes_back_takes_its_note_out_of_the_proposal() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    assert_eq!(retire_proposals(&vault).len(), 1);

    write(r, "legacy/util.cfg", "# back\n");
    write(r, "legacy/service.cfg", "# back\n");
    let report = run(r);
    assert!(report.retire.is_empty(), "{report:?}");
    assert!(retire_proposals(&vault).is_empty());
    assert_eq!(entry_of(r, OLD_SERVICE).gone, None);
}

#[test]
fn the_home_note_reaches_every_folder_of_hand_written_notes() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    // A folder with a map note of its owner's, and one without.
    write(
        &vault,
        "07-Desktop/_index.md",
        "---\ntags: [moc]\n---\n\n# Desktop\n\n> The desktop app.\n\n- [[Shell Behaviour]]\n- [[Risk Gate]]\n",
    );
    write(
        &vault,
        "07-Desktop/Shell Behaviour.md",
        &hand_note("Shell Behaviour", "The window hides to the tray."),
    );
    write(
        &vault,
        "07-Desktop/Risk Gate.md",
        &hand_note("Risk Gate", "Every order passes the gate."),
    );
    write(
        &vault,
        GLOSSARY,
        &hand_note("Glossary", "A `tick` is the smallest step of a price."),
    );

    let report = run(r);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "## 📝 Notes written by hand\n\n- 06-Notes/ — 1 note: [[Glossary]]\n- [[07-Desktop/_index|07-Desktop/]] — 2 notes\n"
        ),
        "{home}"
    );
    // The folders rules write are linked where they always were, once.
    assert!(home.contains("**Start with the architecture flows**"));
    assert!(!home.contains("- 01-Core/"), "{home}");
    assert!(run(r).written.is_empty());
}

#[test]
fn a_wiki_synced_in_a_linked_worktree_keeps_the_name_of_its_repository() {
    let (dir, root) = named_repo(
        "acme",
        &[
            ("Cargo.toml", "[package]\nname = \"acme\"\n"),
            ("src/lib.rs", "//! Acme.\npub fn run() {}\n"),
        ],
    );
    git(&root, &["init", "-q", "-b", "main"]);
    commit_all(&root, "first");
    // A second copy for one task, in a folder named after the task.
    let side = dir.path().join("fix-the-thing");
    git(
        &root,
        &[
            "worktree",
            "add",
            "-q",
            side.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    assert_eq!(cw_wiki::git::repo_name(&root).as_deref(), Some("acme"));
    assert_eq!(cw_wiki::git::repo_name(&side).as_deref(), Some("acme"));

    run(&side);
    let home = read(&side.join("obsidian"), "_HOME.md");
    assert!(home.contains("# acme — Knowledge Vault"), "{home}");
    assert!(!home.contains("fix-the-thing"), "{home}");
    // The wiki written in the main checkout is the same, name for name.
    run(&root);
    assert_eq!(read(&root.join("obsidian"), "_HOME.md"), home);
}

#[test]
fn a_repository_without_code_gets_a_home_note_that_names_no_crates() {
    let (_dir, root) = named_repo(
        "papers",
        &[
            ("README.md", "# Papers\n\nNotes on reading.\n"),
            ("docs/plan.txt", "one\ntwo\n"),
        ],
    );
    let vault = root.join("obsidian");
    write(
        &vault,
        "07-Desktop/Shell Behaviour.md",
        &hand_note("Shell Behaviour", "The window hides to the tray."),
    );
    let report = run(&root);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("A graph-linked tour of the repository.\n"),
        "{home}"
    );
    assert!(
        !home.contains("crates") && !home.contains("packages"),
        "{home}"
    );
    assert!(
        home.contains("- 07-Desktop/ — 1 note: [[Shell Behaviour]]\n"),
        "{home}"
    );
}

#[test]
fn a_proposal_that_waits_for_a_note_of_something_gone_cannot_be_approved() {
    let dir = explained_price();
    let r = dir.path();
    let vault = r.join("obsidian");
    // Its owner edits the note, the code changes: a proposal waits.
    let edited = read(&vault, PRICE).replace(PRICE_GOTCHA, &format!("{PRICE_GOTCHA}\n- Mine."));
    write(&vault, PRICE, &edited);
    run(r);
    change_the_price_comment(r);
    assert_eq!(run(r).proposed, [PRICE]);
    let waiting = proposal::list(&vault).unwrap();
    assert_eq!(waiting.len(), 1);

    // Then the type goes. Without git the note stays, as it is.
    remove_pricing(r);
    let report = run(r);
    assert_eq!(report.superseded, [PRICE], "{report:?}");
    assert_eq!(
        proposal::get(&vault, &waiting[0].id).unwrap().status,
        ProposalStatus::Superseded
    );
    assert!(cw_wiki::explanations::approve(r, &waiting[0].id).is_err());
    assert_eq!(read(&vault, PRICE), edited);
    // Said once: the next run has nothing to overtake.
    assert!(run(r).superseded.is_empty());
}

const BOOK: &str = "01-Core/engine/OrderBook.md";
const LINKER: &str = "06-Notes/Linker.md";
const DIRTY: &str = "06-Notes/Dirty.md";

#[test]
fn links_to_retired_notes_become_plain_words_and_their_attachments_go() {
    let dir = hand_written();
    let r = dir.path();
    let vault = r.join("obsidian");
    // The note that will be retired has a picture of its own and shares one.
    write(
        &vault,
        OLD_SERVICE,
        &hand_note(
            "Old Service",
            "## Source\n\n- `legacy/service.cfg`\n\n![[old-diagram.png]]\n\n![[shared.png]]",
        ),
    );
    write(&vault, "_Attachments/old-diagram.png", "png one");
    write(&vault, "_Attachments/shared.png", "png two");
    write(
        &vault,
        LINKER,
        &hand_note(
            "Linker",
            "Read [[Old Service|the old service]] and [[OrderBook]].\n\n![[shared.png]]\n\n![[missing.png]]",
        ),
    );
    write(&vault, DIRTY, &hand_note("Dirty", "See [[Old Service]]."));
    run(r);
    explain(
        r,
        BOOK,
        &[("How it works", "The settings were in [[Old Service]] once.")],
        "",
    );
    commit_all(r, "more notes");
    retire_legacy(r);
    commit_all(r, "retire legacy");
    run(r);
    // Changed after its last commit: git does not hold it as it is.
    let dirty = read(&vault, DIRTY) + "\nA thought of today.\n";
    write(&vault, DIRTY, &dirty);
    let id = retire_proposals(&vault)[0].id.clone();

    cw_wiki::explanations::approve(r, &id).unwrap();
    assert!(!vault.join(OLD_SERVICE).exists());

    // A note of its owner: the link is plain words, the rest is as it was.
    let linker = read(&vault, LINKER);
    assert!(
        linker.contains("Read the old service and [[OrderBook]].")
            && linker.contains("![[shared.png]]")
            && linker.contains("![[missing.png]]"),
        "{linker}"
    );
    // A note an agent explained: plain words too, and an agent looks again.
    let book = read(&vault, BOOK);
    assert!(
        book.contains("The settings were in Old Service once."),
        "{book}"
    );
    assert_eq!(
        entry_of(r, BOOK).behind,
        ["a note it linked was removed: `Old Service`"]
    );
    // Nothing that git could not give back is touched.
    assert_eq!(read(&vault, DIRTY), dirty);
    // The picture only the retired note showed goes; the shared one stays.
    assert!(!vault.join("_Attachments/old-diagram.png").exists());
    assert!(vault.join("_Attachments/shared.png").exists());

    // The reason stays until an agent writes the note again.
    let report = run(r);
    assert_eq!(report.behind, [BOOK], "{report:?}");
    assert_eq!(read(&vault, BOOK), book);
}

#[test]
fn a_dead_link_of_the_agents_is_mended_in_a_note_whose_facts_did_not_change() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    run(r);
    // As after a note the agent linked was removed by an earlier run.
    explain(
        r,
        BOOK,
        &[(
            "How it works",
            "Prices come from [[No Such Note|the old rules]]. See [[Price]].",
        )],
        "",
    );

    let report = run(r);
    assert_eq!(report.unlinked, [BOOK], "{report:?}");
    assert!(
        report.written.is_empty() && report.merged.is_empty(),
        "{report:?}"
    );
    let note = read(&vault, BOOK);
    assert!(
        note.contains("Prices come from the old rules. See [[Price]]."),
        "{note}"
    );
    assert_eq!(report.link_rate, 1.0);
    assert_eq!(
        entry_of(r, BOOK).behind,
        ["a note it linked was removed: `No Such Note`"]
    );
    assert_eq!(report.behind, [BOOK]);
    // Mended once: the next run changes nothing and keeps the reason.
    let again = run(r);
    assert!(again.unlinked.is_empty(), "{again:?}");
    assert_eq!(read(&vault, BOOK), note);
    assert_eq!(again.behind, [BOOK]);
}

#[test]
fn a_sync_unlinks_what_it_removes_in_the_notes_of_their_owner() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    let reader = "06-Notes/Reader.md";
    write(
        &vault,
        reader,
        &hand_note(
            "Reader",
            "Prices: [[Pricing Module]] and [[Price|the price type]]. Orders: [[OrderBook]].",
        ),
    );
    run(r);
    git(r, &["init", "-q", "-b", "main"]);
    commit_all(r, "code and wiki");
    remove_pricing(r);
    commit_all(r, "retire pricing");

    let report = run(r);
    assert_eq!(report.unlinked, [reader], "{report:?}");
    assert!(
        read(&vault, reader)
            .contains("Prices: Pricing Module and the price type. Orders: [[OrderBook]]."),
        "{}",
        read(&vault, reader)
    );
    assert!(run(r).unlinked.is_empty());
}

#[test]
fn folders_a_run_leaves_empty_are_removed() {
    let dir = fixture();
    let r = dir.path();
    let vault = r.join("obsidian");
    run(r);
    assert!(vault.join("01-Core/cli").is_dir());
    // Left behind by an earlier version, and two folders that are not notes'.
    fs::create_dir_all(vault.join("01-Core/stale/deep")).unwrap();
    fs::create_dir_all(vault.join(".obsidian/plugins")).unwrap();
    fs::create_dir_all(vault.join("_Templates")).unwrap();
    fs::create_dir_all(vault.join("_Attachments")).unwrap();

    fs::remove_dir_all(r.join("crates/cli")).unwrap();
    let report = run(r);
    assert!(
        report.removed.iter().any(|p| p.starts_with("01-Core/cli/")),
        "{report:?}"
    );
    assert!(!vault.join("01-Core/cli").exists());
    assert!(!vault.join("01-Core/stale").exists());
    assert!(vault.join("01-Core/engine").is_dir());
    for kept in [".obsidian/plugins", "_Templates", "_Attachments"] {
        assert!(vault.join(kept).is_dir(), "{kept}");
    }
}

#[test]
fn duplicate_names_in_an_existing_vault_do_not_abort() {
    let dir = fixture();
    let vault = dir.path().join("obsidian");
    let body = "---\ntags: [x]\n---\n\n# Setup\n\n> Mine.\n";
    write(&vault, "01-Backend/Setup.md", body);
    write(&vault, "05-Operations/setup.md", body);
    let report = run(dir.path());
    assert_eq!(report.adopted.len(), 1, "{report:?}");
    assert_eq!(report.skipped.len(), 1, "{report:?}");
    assert_eq!(read(&vault, "01-Backend/Setup.md"), body);
    assert_eq!(read(&vault, "05-Operations/setup.md"), body);
}

fn git(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=Ann", "-c", "user.email=dev@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn commit_all(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", message]);
}

/// Take the price type and its module out of the fixture's code.
fn remove_pricing(root: &Path) {
    fs::remove_file(root.join("crates/engine/src/pricing.rs")).unwrap();
    write(
        root,
        "crates/engine/src/lib.rs",
        "//! Order matching engine.\npub mod book;\n",
    );
    write(
        root,
        "crates/engine/src/book.rs",
        "//! The order book.\n\n/// Holds resting orders.\npub struct OrderBook;\n",
    );
    write(root, "crates/cli/src/main.rs", "fn main() {}\n");
}

const PRICING_MODULE: &str = "01-Core/engine/Pricing Module.md";

/// The fixture as a git repository: a first run done, the note about
/// `Price` explained by an agent, the note about its module edited by
/// hand, and all of it committed.
fn committed_with_written_work() -> tempfile::TempDir {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    write(
        &vault,
        PRICING_MODULE,
        &(read(&vault, PRICING_MODULE) + "\nMy note.\n"),
    );
    git(dir.path(), &["init", "-q", "-b", "main"]);
    commit_all(dir.path(), "code and wiki");
    dir
}

fn kept_gone(report: &Report) -> Vec<(&str, cw_vault::Gone)> {
    report
        .kept_gone
        .iter()
        .map(|kept| (kept.path.as_str(), kept.why))
        .collect()
}

#[test]
fn a_note_nobody_wrote_in_goes_with_its_subject_at_once() {
    let dir = fixture();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    remove_pricing(dir.path());
    let report = run(dir.path());
    for note in [PRICE, PRICING_MODULE] {
        assert!(report.removed.iter().any(|p| p == note), "{report:?}");
        assert!(!vault.join(note).exists());
    }
    assert!(report.kept_gone.is_empty(), "{report:?}");
}

#[test]
fn without_git_written_work_outlives_its_subject() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    let edited = read(&vault, PRICING_MODULE) + "\nMy note.\n";
    write(&vault, PRICING_MODULE, &edited);
    let explained = read(&vault, PRICE);
    remove_pricing(dir.path());

    let report = run(dir.path());
    // Nothing could bring either note back, so neither is deleted. A note
    // nobody wrote in still goes.
    assert_eq!(
        report.removed,
        ["00-Architecture/cli Startup Flow.md"],
        "{report:?}"
    );
    assert_eq!(
        kept_gone(&report),
        [
            (PRICE, cw_vault::Gone::Unsaved),
            (PRICING_MODULE, cw_vault::Gone::Unsaved)
        ]
    );
    assert_eq!(read(&vault, PRICE), explained);
    assert_eq!(read(&vault, PRICING_MODULE), edited);
    assert!(vault.join("01-Core/engine/Price.openui").exists());
    assert_eq!(
        entry_of(dir.path(), PRICE).gone,
        Some(cw_vault::Gone::Unsaved)
    );
    // The next run says the same and still deletes nothing.
    assert_eq!(kept_gone(&run(dir.path())).len(), 2);
}

#[test]
fn written_work_waits_until_the_deletion_is_committed() {
    let dir = committed_with_written_work();
    let vault = dir.path().join("obsidian");
    remove_pricing(dir.path());

    let report = run(dir.path());
    assert_eq!(
        report.removed,
        ["00-Architecture/cli Startup Flow.md"],
        "{report:?}"
    );
    assert_eq!(
        kept_gone(&report),
        [
            (PRICE, cw_vault::Gone::Uncommitted),
            (PRICING_MODULE, cw_vault::Gone::Uncommitted)
        ]
    );
    assert!(vault.join(PRICE).exists() && vault.join(PRICING_MODULE).exists());

    // The file comes back: the notes describe something again.
    git(dir.path(), &["checkout", "-q", "--", "crates"]);
    let report = run(dir.path());
    assert!(
        report.kept_gone.is_empty() && report.removed.is_empty(),
        "{report:?}"
    );
    let entry = entry_of(dir.path(), PRICE);
    assert_eq!(entry.gone, None);
    assert!(entry.explained.is_some());
    assert!(read(&vault, PRICE).contains(PRICE_WORKS));
}

#[test]
fn committed_written_work_goes_once_the_deletion_is_committed() {
    let dir = committed_with_written_work();
    let vault = dir.path().join("obsidian");
    remove_pricing(dir.path());
    run(dir.path());
    commit_all(dir.path(), "retire pricing");

    let report = run(dir.path());
    // The explained note and the note edited by hand both go: git has them.
    for note in [PRICE, PRICING_MODULE] {
        assert!(report.removed.iter().any(|p| p == note), "{report:?}");
        assert!(!vault.join(note).exists());
    }
    assert!(report.kept_gone.is_empty(), "{report:?}");
    assert!(!vault.join("01-Core/engine/Price.openui").exists());
    assert!(VaultMeta::load(&vault).unwrap().by_path(PRICE).is_none());
    assert_eq!(report.link_rate, 1.0);
}

#[test]
fn a_note_git_cannot_bring_back_stays() {
    let dir = committed_with_written_work();
    let vault = dir.path().join("obsidian");
    remove_pricing(dir.path());
    commit_all(dir.path(), "retire pricing");
    // Written after the last commit: deleting the note would lose it.
    let edited = read(&vault, PRICE) + "\nOne more line of mine.\n";
    write(&vault, PRICE, &edited);

    let report = run(dir.path());
    assert_eq!(kept_gone(&report), [(PRICE, cw_vault::Gone::Unsaved)]);
    assert_eq!(read(&vault, PRICE), edited);
    assert!(
        report.removed.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );

    // Once it is committed, the next run removes it.
    commit_all(dir.path(), "wiki");
    let report = run(dir.path());
    assert!(report.removed.iter().any(|p| p == PRICE), "{report:?}");
    assert!(!vault.join(PRICE).exists());
}

/// A repository in a folder with a known name, so notes named after the
/// repository have a known path.
fn named_repo(name: &str, files: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(name);
    for (rel, text) in files {
        write(&root, rel, text);
    }
    (dir, root)
}

/// Run twice: the first run must write a vault that lints clean with every
/// link resolving, the second must write nothing.
fn run_settled(root: &Path) -> Report {
    let first = run(root);
    assert_eq!(first.link_rate, 1.0, "{first:?}");
    assert!(first.proposed.is_empty() && first.removed.is_empty());

    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let registry = meta.registry().unwrap();
    for entry in meta.notes.values() {
        let text = read(&vault, &entry.path);
        let errors: Vec<_> = cw_vault::lint(
            &text,
            &entry.path,
            entry.kind,
            &registry,
            cw_vault::Mode::Strict,
        )
        .into_iter()
        .filter(|i| i.severity == cw_vault::Severity::Error)
        .collect();
        assert!(errors.is_empty(), "{}: {errors:?}", entry.path);
    }

    let second = run(root);
    assert!(second.written.is_empty(), "{:?}", second.written);
    assert_eq!(second.kept, first.written.len());
    first
}

fn assert_notes(root: &Path, paths: &[&str]) {
    let vault = root.join("obsidian");
    for path in paths {
        assert!(
            vault.join(path).exists(),
            "missing {path}; have {:?}",
            VaultMeta::load(&vault)
                .unwrap()
                .notes
                .values()
                .map(|e| e.path.clone())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn a_python_package_gets_a_full_vault() {
    let (_dir, root) = named_repo(
        "pyshop",
        &[
            (
                "pyproject.toml",
                "[project]\nname = \"shop\"\ndependencies = [\"requests\"]\n",
            ),
            (
                "shop/__init__.py",
                "\"\"\"Order handling for a small shop.\"\"\"\n",
            ),
            (
                "shop/__main__.py",
                "from shop.orders import OrderBook\nfrom shop.pricing import total\n\n\ndef main():\n    book = OrderBook()\n    book.add(3)\n    print(total(book.items))\n\n\nmain()\n",
            ),
            (
                "shop/orders.py",
                "\"\"\"Orders and where they are kept.\"\"\"\nimport requests\n\n\nclass OrderBook:\n    \"\"\"Holds the orders of one customer.\"\"\"\n\n    def __init__(self):\n        self.items = []\n\n    def add(self, quantity):\n        \"\"\"Add an order line.\"\"\"\n        self.items.append(quantity)\n\n    def sync(self, url):\n        return requests.post(url, json=self.items)\n\n\ndef load_orders(url):\n    return requests.get(url).json()\n\n\ndef save_orders(book, url):\n    return book.sync(url)\n",
            ),
            (
                "shop/pricing.py",
                "\"\"\"Price arithmetic.\"\"\"\nimport requests\n\n\ndef total(items):\n    \"\"\"Sum of all order lines.\"\"\"\n    return sum(items)\n\n\ndef tax(amount):\n    return amount * 0.2\n\n\ndef rate(url):\n    return requests.get(url).json()\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/shop/shop.md",
            "01-Core/shop/Orders Module.md",
            "01-Core/shop/Pricing Module.md",
            "01-Core/shop/OrderBook.md",
            "00-Architecture/shop Startup Flow.md",
            "03-Integrations/requests.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**pyshop** is a Python codebase of 1 package and 5 source files."),
        "{home}"
    );
    assert!(
        home.contains("[[01-Core/shop/_index|shop/]] — order handling for a small shop."),
        "{home}"
    );

    let unit = read(&vault, "01-Core/shop/shop.md");
    assert!(unit.starts_with(
        "---\ntags: [core, shop]\n---\n\n# shop\n\n> Order handling for a small shop.\n"
    ));
    assert!(unit.contains("- `pyproject.toml` — Python project manifest"));
    assert!(unit.contains("- `shop/__init__.py` — package root"));
    assert!(unit.contains("Runs from `__main__.py`."), "{unit}");
    assert!(unit.contains("- [[Orders Module]] — orders and where they are kept."));

    let book = read(&vault, "01-Core/shop/OrderBook.md");
    assert!(book.contains("> Holds the orders of one customer."));
    assert!(book.contains("Declared as `class OrderBook`."));
    assert!(book.contains("## See also\n\n- [[_index]]\n- [[Orders Module]]"));

    let flow = read(&vault, "00-Architecture/shop Startup Flow.md");
    assert!(flow.contains("```mermaid\nsequenceDiagram"));
    assert!(flow.contains("from the `__main__.py` entry point of `shop`"));
    assert!(flow.contains("- [[OrderBook]]") && flow.contains("- [[Pricing Module]]"));

    let requests = read(&vault, "03-Integrations/requests.md");
    assert!(requests.contains("> External package `requests`, imported by 2 source files."));
    assert!(requests.contains("- `pyproject.toml` — declares the dependency"));

    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("- `pyproject.toml` — Python project manifest"));
    assert!(
        ops.contains("python -m pip install -e .\npython -m shop\n"),
        "{ops}"
    );
    assert!(!ops.contains("cargo"), "{ops}");
}

#[test]
fn a_typescript_package_gets_a_full_vault() {
    let (_dir, root) = named_repo(
        "storefront",
        &[
            (
                "package.json",
                "{\n  \"name\": \"webshop\",\n  \"description\": \"Storefront for the shop\",\n  \"main\": \"dist/index.js\",\n  \"scripts\": { \"build\": \"tsc\", \"start\": \"node dist/index.js\" },\n  \"dependencies\": { \"express\": \"^4.0.0\" }\n}\n",
            ),
            (
                "src/index.ts",
                "import express from \"express\";\nimport { Cart } from \"./cart\";\nimport { render } from \"./view\";\n\nconst app = express();\n\nfunction main(): void {\n  const cart = new Cart();\n  cart.add(2);\n  render(cart.total());\n  app.listen(3000);\n}\n\nmain();\n",
            ),
            (
                "src/cart.ts",
                "import express from \"express\";\n\n/** Something with a price. */\nexport interface Priced {\n  price(): number;\n}\n\n/** The items a visitor wants to buy. */\nexport class Cart implements Priced {\n  items: number[] = [];\n  add(n: number): void {\n    this.items.push(n);\n  }\n  total(): number {\n    return this.items.length;\n  }\n  price(): number {\n    return this.total();\n  }\n}\n\nexport function cartRouter() {\n  return express.Router();\n}\n",
            ),
            (
                "src/view.ts",
                "export function header(): string {\n  return \"shop\";\n}\nexport function footer(): string {\n  return \"bye\";\n}\nexport function render(total: number): string {\n  return header() + total + footer();\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/webshop/webshop.md",
            "01-Core/webshop/Cart Module.md",
            "01-Core/webshop/View Module.md",
            "01-Core/webshop/Cart.md",
            "00-Architecture/webshop Startup Flow.md",
            "03-Integrations/express.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**storefront** is a TypeScript codebase of 1 package and 4 source files."),
        "{home}"
    );
    let unit = read(&vault, "01-Core/webshop/webshop.md");
    assert!(unit.contains("> Storefront for the shop."), "{unit}");
    assert!(unit.contains("- `package.json` — package manifest"));
    assert!(unit.contains("Runs from `index.ts`."), "{unit}");
    assert!(unit.contains("- [[Cart Module]]") && unit.contains("- [[View Module]]"));

    let cart = read(&vault, "01-Core/webshop/Cart.md");
    assert!(cart.contains("> The items a visitor wants to buy."));
    assert!(cart.contains("- `src/cart.ts` — definition of `Cart`"));

    let express = read(&vault, "03-Integrations/express.md");
    assert!(express.contains("- `package.json` — declares the dependency"));
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("npm install\nnpm run build\nnpm run start\n"),
        "{ops}"
    );
}

#[test]
fn a_mixed_repository_documents_every_language() {
    let (_dir, root) = named_repo(
        "mixed",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"engine\"\ndescription = \"Order matching engine\"\n",
            ),
            ("src/lib.rs", "//! Order matching engine.\npub mod book;\n"),
            (
                "src/book.rs",
                "//! The order book.\n\n/// Holds resting orders.\npub struct OrderBook { pub depth: u64 }\n\nimpl OrderBook {\n    /// Create an empty book.\n    pub fn new() -> Self { Self { depth: 0 } }\n}\n",
            ),
            ("requirements.txt", "requests>=2\n"),
            (
                "analysis/__init__.py",
                "\"\"\"Reports on recorded trades.\"\"\"\n",
            ),
            (
                "analysis/report.py",
                "\"\"\"Daily trade reports.\"\"\"\n\n\nclass Report:\n    \"\"\"One day of trades.\"\"\"\n\n    def __init__(self):\n        self.rows = []\n\n    def add(self, row):\n        self.rows.append(row)\n\n    def total(self):\n        return len(self.rows)\n\n\ndef build(rows):\n    report = Report()\n    for row in rows:\n        report.add(row)\n    return report\n\n\nif __name__ == \"__main__\":\n    print(build([1, 2]).total())\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/engine/engine.md",
            "01-Core/engine/OrderBook.md",
            "01-Core/analysis/analysis.md",
            "01-Core/analysis/Report Module.md",
            "01-Core/analysis/Report.md",
            "00-Architecture/Package Dependency Flow.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**mixed** is a Rust and Python codebase of 1 crate, 1 Python package and 6 source files."
        ),
        "{home}"
    );
    assert!(home.contains("[[01-Core/engine/_index|engine/]]"));
    assert!(home.contains("[[01-Core/analysis/_index|analysis/]]"));

    // Rust notes keep their wording next to the Python ones.
    let engine = read(&vault, "01-Core/engine/engine.md");
    assert!(engine.contains("- `Cargo.toml` — package manifest"));
    assert!(engine.contains("Builds a library."));
    let report = read(&vault, "01-Core/analysis/Report.md");
    assert!(
        report
            .starts_with("---\ntags: [core, analysis]\n---\n\n# Report\n\n> One day of trades.\n")
    );

    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("The repository holds 1 crate and 1 Python package."));
    assert!(ops.contains("cargo test --workspace"));
    assert!(ops.contains("python -m pip install -r requirements.txt"));
    assert!(ops.contains("python analysis/report.py"), "{ops}");
}

#[test]
fn a_java_module_gets_a_full_vault() {
    let pkg = "src/main/java/com/acme";
    let (_dir, root) = named_repo(
        "billing",
        &[
            (
                "pom.xml",
                "<project>\n  <artifactId>billing</artifactId>\n  <dependencies>\n    <dependency><groupId>org.slf4j</groupId></dependency>\n  </dependencies>\n</project>\n",
            ),
            (
                &format!("{pkg}/text/Named.java"),
                "package com.acme.text;\n\n/** Anything with a display name. */\npublic interface Named {\n    String name();\n}\n",
            ),
            (
                &format!("{pkg}/text/Label.java"),
                "package com.acme.text;\n\nimport org.slf4j.Logger;\n\n/** A printable label. */\npublic class Label implements Named {\n    private final String text;\n\n    public Label(String text) {\n        this.text = text;\n    }\n\n    public String name() {\n        return text;\n    }\n\n    public String upper() {\n        return text.toUpperCase();\n    }\n}\n",
            ),
            (
                &format!("{pkg}/text/Title.java"),
                "package com.acme.text;\n\nimport org.slf4j.Logger;\n\npublic class Title implements Named {\n    public String name() {\n        return \"title\";\n    }\n}\n",
            ),
            (
                &format!("{pkg}/app/App.java"),
                "package com.acme.app;\n\nimport com.acme.text.Label;\nimport com.acme.text.Title;\n\npublic class App {\n    public static void main(String[] args) {\n        Label label = new Label(\"x\");\n        Title title = new Title();\n        System.out.println(label.upper() + title.name());\n    }\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/billing/billing.md",
            "01-Core/billing/Text Module.md",
            "01-Core/billing/Label.md",
            "03-Integrations/org.slf4j.md",
            "04-Patterns/Implementing Named Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**billing** is a Java codebase of 1 module and 5 source files."),
        "{home}"
    );
    let pattern = read(&vault, "04-Patterns/Implementing Named Pattern.md");
    assert!(
        pattern.contains("```java\nclass NewType implements Named {\n    String name() {"),
        "{pattern}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("- `pom.xml` — Maven build") && ops.contains("mvn package"));
}

#[test]
fn a_kotlin_module_gets_a_full_vault() {
    let kt = "src/main/kotlin/com/acme";
    let (_dir, root) = named_repo(
        "billing",
        &[
            ("settings.gradle.kts", "rootProject.name = \"billing\"\n"),
            (
                "build.gradle.kts",
                "plugins { kotlin(\"jvm\") }\n\ndependencies {\n    implementation(\"org.jetbrains.kotlinx:kotlinx-coroutines-core:1.7.3\")\n    implementation(libs.slf4j.api)\n}\n",
            ),
            (
                "gradle/libs.versions.toml",
                "[libraries]\nslf4j-api = \"org.slf4j:slf4j-api:2.0.9\"\n",
            ),
            ("gradlew", "#!/bin/sh\n"),
            (
                &format!("{kt}/text/Named.kt"),
                "package com.acme.text\n\n/** Anything with a display name. */\ninterface Named {\n    fun name(): String\n}\n",
            ),
            (
                &format!("{kt}/text/Label.kt"),
                "package com.acme.text\n\nimport kotlinx.coroutines.launch\nimport org.slf4j.Logger\n\n/** A printable label. */\nclass Label(private val text: String) : Named {\n    override fun name(): String = text\n\n    fun upper(): String = text.uppercase()\n}\n\nfun shout(label: Label): String = label.upper()\n",
            ),
            (
                &format!("{kt}/text/Title.kt"),
                "package com.acme.text\n\nimport org.slf4j.Logger\n\nclass Title : Named {\n    override fun name() = \"title\"\n}\n",
            ),
            (
                &format!("{kt}/app/Main.kt"),
                "package com.acme.app\n\nimport com.acme.text.Label\nimport com.acme.text.Title\nimport com.acme.text.shout\nimport kotlinx.coroutines.launch\n\nfun main() {\n    val label = Label(\"x\")\n    println(shout(label) + Title().name())\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/billing/billing.md",
            "01-Core/billing/Text Module.md",
            "01-Core/billing/Named.md",
            "03-Integrations/org.slf4j.md",
            "03-Integrations/kotlinx.coroutines.md",
            "04-Patterns/Implementing Named Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**billing** is a Kotlin codebase of 1 module and 8 source files."),
        "{home}"
    );
    assert!(
        home.contains("— Kotlin module `billing` with 2 modules."),
        "{home}"
    );
    let unit = read(&vault, "01-Core/billing/billing.md");
    assert!(unit.contains("Runs from `Main.kt`."), "{unit}");
    assert!(
        unit.contains("- `build.gradle.kts` — Gradle build"),
        "{unit}"
    );
    // A library named by its alias in the version catalog, and one named in
    // the string a Kotlin build writes; `kotlinx` is a library, not the platform.
    let slf4j = read(&vault, "03-Integrations/org.slf4j.md");
    assert!(
        slf4j.contains("- `build.gradle.kts` — declares the dependency: version `2.0.9`"),
        "{slf4j}"
    );
    let coroutines = read(&vault, "03-Integrations/kotlinx.coroutines.md");
    assert!(
        coroutines.contains("- `build.gradle.kts` — declares the dependency: version `1.7.3`"),
        "{coroutines}"
    );
    let pattern = read(&vault, "04-Patterns/Implementing Named Pattern.md");
    assert!(
        pattern.contains("```kotlin\nclass NewType : Named {\n    override fun name(): String {"),
        "{pattern}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `build.gradle.kts` — Gradle build")
            && ops.contains("```sh\n./gradlew build\n```"),
        "{ops}"
    );
}

#[test]
fn a_module_of_java_and_kotlin_is_one_unit() {
    let (_dir, root) = named_repo(
        "shop",
        &[
            ("build.gradle.kts", "plugins { kotlin(\"jvm\") }\n"),
            (
                "src/main/java/com/acme/store/Item.java",
                "package com.acme.store;\n\n/** A thing for sale. */\npublic class Item {\n    public int price() {\n        return Tax.rate();\n    }\n}\n",
            ),
            (
                "src/main/kotlin/com/acme/store/Tax.kt",
                "package com.acme.store\n\n/** The tax. */\nobject Tax {\n    fun rate(): Int = 3\n}\n",
            ),
            (
                "src/main/kotlin/com/acme/store/Cart.kt",
                "package com.acme.store\n\n/** What a customer holds. */\nclass Cart {\n    fun total(item: Item): Int = item.price() + Tax.rate()\n}\n",
            ),
            (
                "src/main/kotlin/com/acme/app/Main.kt",
                "package com.acme.app\n\nimport com.acme.store.Cart\nimport com.acme.store.Item\n\nfun main() {\n    println(Cart().total(Item()))\n}\n",
            ),
            (
                "src/test/kotlin/com/acme/store/CartTest.kt",
                "package com.acme.store\n\nimport org.junit.jupiter.api.Test\n\nclass CartTest {\n    @Test\n    fun totals() {\n        Cart().total(Item())\n    }\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/shop/shop.md",
            "01-Core/shop/Store Module.md",
            "01-Core/shop/Tax.md",
        ],
    );
    let vault = root.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**shop** is a Kotlin codebase of 1 module and 6 source files."),
        "{home}"
    );
    let unit = read(&vault, "01-Core/shop/shop.md");
    assert!(
        unit.contains("> Kotlin and Java module `shop` with 2 modules."),
        "{unit}"
    );
    // One package, one note, whichever language wrote its types.
    let store = read(&vault, "01-Core/shop/Store Module.md");
    for line in [
        "- `public class Item` — A thing for sale.",
        "- `class Cart` — what a customer holds.",
        "- [[Tax]] — the tax.",
        "1. `Item.price` calls `Tax.rate` in [[Tax]].",
        "2. `Cart.total` calls `Tax.rate` in [[Tax]].",
    ] {
        assert!(store.contains(line), "{line}\n{store}");
    }
    // The test file is test code: no note of its own.
    assert!(!vault.join("01-Core/shop/CartTest.md").exists());
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("```sh\ngradle build\n```"), "{ops}");
}

/// A repository whose code says enough for a note to explain it: a module
/// comment of several parts, calls in a known order, items with and without
/// a comment, and a package from outside.
fn explained() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(
        r,
        "crates/app/Cargo.toml",
        "[package]\nname = \"app\"\n[dependencies]\nstore = { path = \"../store\" }\nserde = { version = \"1\", features = [\"derive\"] }\n",
    );
    write(
        r,
        "crates/app/src/main.rs",
        "use serde::Serialize;\nuse store::settings;\n\nfn main() {\n    if settings::enabled() {\n        settings::set(false);\n    }\n}\n",
    );
    write(
        r,
        "crates/store/Cargo.toml",
        "[package]\nname = \"store\"\n[dependencies]\nserde = \"1\"\n",
    );
    write(
        r,
        "crates/store/src/lib.rs",
        "//! Storage.\npub mod many;\npub mod settings;\n",
    );
    write(
        r,
        "crates/store/src/settings.rs",
        "//! Keeps the one setting. It is a file beside the program.\n//!\n//! Only an installed copy has it.\n//!\n//! # Errors\n//!\n//! A missing file reads as off, see `127.0.0.1:8080`.\n//!\n//! ```\n//! # use store::settings;\n//! settings::set(true);\n//! ```\nuse serde::Deserialize;\n\n/// Name of the file.\nconst FILE: &str = \"setting.txt\";\n\n/// Whether the setting is on.\n/// `false` when the file is gone.\npub fn enabled() -> bool {\n    parse(&read(FILE))\n}\n\n/// Turn the setting on or off.\npub fn set(on: bool) {\n    if on {\n        write(FILE)\n    } else {\n        remove(FILE)\n    }\n}\n\nfn read(name: &str) -> String {\n    name.to_string()\n}\n\nfn parse(text: &str) -> bool {\n    text == \"on\"\n}\n\nfn write(name: &str) {\n    let _ = name;\n}\n\nfn remove(name: &str) {\n    let _ = read(name);\n}\n\nfn unused_helper() {}\n",
    );
    let many: String = (0..23)
        .map(|i| format!("/// Step {i}.\npub fn step_{i:02}() {{}}\n"))
        .collect();
    write(
        r,
        "crates/store/src/many.rs",
        &format!("//! Many steps.\n{many}"),
    );
    dir
}

#[test]
fn a_module_note_explains_before_it_lists() {
    let dir = explained();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    let note = read(&vault, "01-Core/store/Settings Module.md");

    // The whole comment after its first sentence, made safe for a note: no
    // heading of the comment's own, no hidden doctest line, no code span
    // that reads as a line number.
    assert!(
        note.contains(
            "> Keeps the one setting.\n\n## What it does\n\nIt is a file beside the program.\n\nOnly an installed copy has it.\n\nErrors:\n\nA missing file reads as off, see 127.0.0.1:8080.\n\n```rust\nsettings::set(true);\n```\n\n## Source\n"
        ),
        "{note}"
    );

    // Who calls in, and what each call does next, in the order of the
    // source: `parse(&read(FILE))` names `parse` first.
    assert!(
        note.contains(
            "## How it works\n\n1. `main` in [[app]] calls `enabled`. `enabled` calls `parse`, then `read`.\n2. `main` in [[app]] calls `set`. `set` calls `write`, then `remove`. `remove` calls `read`.\n\nCalls are listed in the order of the source"
        ),
        "{note}"
    );

    // Every item in source order: its signature and its whole comment, or
    // what the code says of one that has no comment.
    let items = [
        "- `const FILE: &str` — name of the file.",
        "- `pub fn enabled() -> bool` — whether the setting is on. `false` when the file is gone.",
        "- `pub fn set(on: bool)` — turn the setting on or off.",
        "- `fn read(name: &str) -> String` — private function, returns `String`; called by `enabled`, `remove`.",
        "- `fn parse(text: &str) -> bool` — private function, returns `bool`; called by `enabled`.",
        "- `fn write(name: &str)` — private function; called by `set`.",
        "- `fn remove(name: &str)` — private function; called by `set`.",
    ];
    let listed = note.split("## Items\n\n").nth(1).unwrap();
    assert!(listed.starts_with(&items.join("\n")), "{listed}");
    assert!(
        listed.contains("\n\nAnd 1 more private item with no comment.\n"),
        "{listed}"
    );
    assert!(!note.contains("unused_helper"));

    let at = |heading: &str| note.find(&format!("\n## {heading}\n")).unwrap();
    assert!(at("What it does") < at("Source"));
    assert!(at("Source") < at("How it works"));
    assert!(at("How it works") < at("Items"));
    assert!(at("Items") < at("Used by"));

    // A long list stops, and says how much it leaves out.
    let many = read(&vault, "01-Core/store/Many Module.md");
    assert_eq!(many.matches("\n- `pub fn step_").count(), 20, "{many}");
    assert!(many.contains("\n\nAnd 3 more items.\n"), "{many}");
}

/// Says what `serde` is, as a machine with cargo's cache would.
struct KnowsSerde;

impl cw_wiki::manifests::PackageInfo for KnowsSerde {
    fn describe(
        &self,
        _language: cw_core::Language,
        package: &str,
        _version: Option<&str>,
    ) -> Option<String> {
        (package == "serde").then(|| "A serialization framework".to_string())
    }
}

#[test]
fn an_integration_note_says_what_is_taken_and_at_which_version() {
    let dir = explained();
    let root = dir.path();
    run(root);
    let vault = root.join("obsidian");
    let path = "03-Integrations/serde.md";
    let note = read(&vault, path);
    assert!(
        note.contains("- [[Settings Module]] — imports `Deserialize`"),
        "{note}"
    );
    assert!(note.contains("- [[app]] — imports `Serialize`"), "{note}");
    // Each build file with what it asks for; two that differ are two lines.
    assert!(
        note.contains(
            "- `crates/app/Cargo.toml` — declares the dependency: version `1`, features `derive`\n"
        ),
        "{note}"
    );
    assert!(
        note.contains("- `crates/store/Cargo.toml` — declares the dependency: version `1`\n"),
        "{note}"
    );
    // Nothing in the repository says what the package is.
    assert!(!note.contains("## What it does"));
    assert!(!vault.join(".codewiki/packages.json").exists());

    // A machine that knows writes it, and keeps it in the vault.
    let facts = scan_repo(root).unwrap();
    let metrics = analyze(&facts);
    let commit = Some("commit-1".to_string());
    let report =
        cw_wiki::generate_with(root, &facts, &metrics, commit.clone(), &KnowsSerde).unwrap();
    assert_eq!(report.written, [path]);
    let described = read(&vault, path);
    assert!(
        described.contains("\n## What it does\n\nA serialization framework.\n\n## Used for\n"),
        "{described}"
    );
    // A machine that does not know then writes the same note.
    let report = generate(root, &facts, &metrics, commit).unwrap();
    assert!(report.written.is_empty(), "{report:?}");
    assert_eq!(read(&vault, path), described);
}

#[test]
fn rules_draw_no_picture_and_remove_the_ones_they_drew_before() {
    let dir = fixture();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    // A picture explains what a note says, which rules cannot know.
    let pictures = |folder: &str| {
        fs::read_dir(vault.join(folder))
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().extension().is_some_and(|e| e == "openui"))
            .count()
    };
    assert_eq!(pictures("01-Core/engine"), 0);
    assert_eq!(pictures("00-Architecture"), 0);

    // An earlier version drew tiles and charts for every note. Such a file
    // would still be served with its note, drawn with components the app
    // no longer has.
    let old = "01-Core/engine/engine.openui";
    write(
        &vault,
        old,
        "root = Card([f0])\nf0 = Stat(\"Modules\", \"2\")\n",
    );
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path("01-Core/engine/engine.md").unwrap().id.clone();
    meta.notes.get_mut(&id).unwrap().illustration = Some(old.to_string());
    meta.save(&vault).unwrap();

    let report = run(dir.path());
    assert!(report.written.is_empty(), "{report:?}");
    assert!(!vault.join(old).exists());
    let meta = VaultMeta::load(&vault).unwrap();
    assert_eq!(
        meta.by_path("01-Core/engine/engine.md")
            .unwrap()
            .illustration,
        None
    );
}

#[test]
fn every_explainable_note_splits_and_joins_to_itself() {
    // An agent's sections are woven into a note by its sections. A note
    // that did not come back to the letter would be rewritten by a weave
    // that changed nothing.
    for dir in [fixture(), explained()] {
        run(dir.path());
        let vault = dir.path().join("obsidian");
        let meta = VaultMeta::load(&vault).unwrap();
        let mut checked = 0;
        for entry in meta.notes.values().filter(|e| e.kind.explainable()) {
            let text = read(&vault, &entry.path);
            let (head, sections) = cw_vault::note::split(&text);
            assert_eq!(
                cw_vault::note::join(&head, &sections),
                text,
                "{}",
                entry.path
            );
            // Woven with nothing of an agent's, it is the same note.
            assert_eq!(cw_vault::weave(&text, &[], entry.kind).text, text);
            // Every heading is one of its kind: nothing would be moved.
            for section in &sections {
                assert!(
                    entry.kind.sections().contains(&&*section.heading),
                    "{}: {}",
                    entry.path,
                    section.heading
                );
            }
            checked += 1;
        }
        assert!(checked > 3, "{checked}");
    }
}

/// The picture an agent gave the section `How it works` of the note about
/// `Price`.
const PRICE_PICTURE: &str = "# section: How it works\nroot = Picture([f])\nf = Flow([Step(\"A number of ticks\"), Step(\"One price\")])\n";

/// What a submission does to a note, done by hand: weave the agent's
/// sections into the note on disk, save its pictures beside it, and record
/// in the manifest who explained it and from which files.
fn explain(root: &Path, note: &str, sections: &[(&str, &str)], pictures: &str) {
    let vault = root.join("obsidian");
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(note).unwrap().id.clone();
    let entry = meta.notes.get_mut(&id).unwrap();
    let agent: Vec<cw_vault::Section> = sections
        .iter()
        .map(|(heading, body)| cw_vault::Section {
            heading: heading.to_string(),
            body: body.to_string(),
        })
        .collect();
    let woven = cw_vault::weave(&read(&vault, note), &agent, entry.kind);
    assert!(woven.folded.is_empty(), "{:?}", woven.folded);
    write(&vault, note, &woven.text);
    entry.body_hash = cw_vault::body_hash(&woven.text);
    entry.model = Some("test-agent".into());
    entry.explained = Some(cw_vault::Explained {
        sections: woven.written,
        sources: entry.sources.clone(),
        commit: Some("commit-1".into()),
    });
    if !pictures.is_empty() {
        let file = note.replace(".md", ".openui");
        write(&vault, &file, pictures);
        entry.illustration = Some(file);
    }
    meta.save(&vault).unwrap();
}

const PRICE: &str = "01-Core/engine/Price.md";
const PRICE_WORKS: &str =
    "A price counts ticks, and one tick is the smallest step a price can move.";
const PRICE_GOTCHA: &str = "- A price is never negative: the type holds an unsigned number.";

/// The fixture with a first run done and the note about `Price` explained.
fn explained_price() -> tempfile::TempDir {
    let dir = fixture();
    run(dir.path());
    explain(
        dir.path(),
        PRICE,
        &[("How it works", PRICE_WORKS), ("Gotchas", PRICE_GOTCHA)],
        PRICE_PICTURE,
    );
    dir
}

fn entry_of(root: &Path, note: &str) -> cw_vault::NoteEntry {
    VaultMeta::load(&root.join("obsidian"))
        .unwrap()
        .by_path(note)
        .unwrap()
        .clone()
}

fn change_the_price_comment(root: &Path) {
    let pricing = read(root, "crates/engine/src/pricing.rs").replace(
        "A price in integer ticks.",
        "A price in integer ticks of one cent.",
    );
    write(root, "crates/engine/src/pricing.rs", &pricing);
}

#[test]
fn a_run_counts_the_notes_no_agent_has_explained() {
    let dir = fixture();
    let first = run(dir.path());
    let meta = VaultMeta::load(&dir.path().join("obsidian")).unwrap();
    let explainable = meta.notes.values().filter(|e| e.kind.explainable()).count();
    assert!(explainable > 3);
    assert_eq!(first.unexplained, explainable);
    assert!(first.merged.is_empty() && first.behind.is_empty());
    assert_eq!(run(dir.path()).unexplained, explainable);

    explain(dir.path(), PRICE, &[("Gotchas", PRICE_GOTCHA)], "");
    let after = run(dir.path());
    assert_eq!(after.unexplained, explainable - 1);
    // An explanation is not a change by hand: nothing is proposed or
    // written, and the note is not behind.
    assert!(
        after.written.is_empty() && after.proposed.is_empty(),
        "{after:?}"
    );
    assert!(
        after.merged.is_empty() && after.behind.is_empty(),
        "{after:?}"
    );

    // A note its owner changed leaves the agents' queue.
    let book = "01-Core/engine/OrderBook.md";
    let vault = dir.path().join("obsidian");
    write(&vault, book, &(read(&vault, book) + "\nMy own line.\n"));
    assert_eq!(run(dir.path()).unexplained, explainable - 2);
}

#[test]
fn a_code_change_refreshes_the_facts_and_keeps_the_explanation() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    change_the_price_comment(dir.path());
    let report = run(dir.path());

    assert_eq!(report.merged, [PRICE], "{report:?}");
    assert!(!report.written.iter().any(|p| p == PRICE), "{report:?}");
    assert!(report.proposed.is_empty(), "{report:?}");
    let note = read(&vault, PRICE);
    // The rules' part follows the code.
    assert!(
        note.contains("> A price in integer ticks of one cent."),
        "{note}"
    );
    // The agent's part is its own, to the letter, and in its place.
    assert!(note.contains(&format!("## How it works\n\n{PRICE_WORKS}\n")));
    assert!(note.contains(&format!("## Gotchas\n\n{PRICE_GOTCHA}\n\n## See also")));
    assert_eq!(read(&vault, "01-Core/engine/Price.openui"), PRICE_PICTURE);

    let entry = entry_of(dir.path(), PRICE);
    assert_eq!(entry.model.as_deref(), Some("test-agent"));
    let explained = entry.explained.clone().unwrap();
    assert_eq!(explained.sections, ["How it works", "Gotchas"]);
    assert_eq!(explained.commit.as_deref(), Some("commit-1"));
    assert_eq!(
        entry.illustration.as_deref(),
        Some("01-Core/engine/Price.openui")
    );
    // The explanation was written from the file as it was: it may be
    // behind now, and the note says so until an agent writes again.
    assert_eq!(report.behind, [PRICE]);
    assert_eq!(entry.behind, ["crates/engine/src/pricing.rs changed"]);
    // The note is as CodeWiki left it: not one a person edited.
    assert_eq!(entry.body_hash, cw_vault::body_hash(&note));

    let again = run(dir.path());
    assert!(
        again.merged.is_empty() && again.written.is_empty(),
        "{again:?}"
    );
    assert_eq!(again.behind, [PRICE]);
    assert_eq!(read(&vault, PRICE), note);
    assert_eq!(entry_of(dir.path(), PRICE), entry);
}

#[test]
fn a_change_the_rules_do_not_show_still_marks_the_explanation_behind() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    let before = read(&vault, PRICE);
    // A function's body: no fact of the note changes.
    let pricing =
        read(dir.path(), "crates/engine/src/pricing.rs").replace("{ Price(0) }", "{ Price(0u64) }");
    write(dir.path(), "crates/engine/src/pricing.rs", &pricing);
    let report = run(dir.path());
    assert!(
        report.merged.is_empty() && report.written.is_empty(),
        "{report:?}"
    );
    assert_eq!(read(&vault, PRICE), before);
    assert_eq!(report.behind, [PRICE]);
    assert_eq!(
        entry_of(dir.path(), PRICE).behind,
        ["crates/engine/src/pricing.rs changed"]
    );

    // The file as it was again: the explanation is not behind any more.
    let pricing = pricing.replace("{ Price(0u64) }", "{ Price(0) }");
    write(dir.path(), "crates/engine/src/pricing.rs", &pricing);
    let report = run(dir.path());
    assert!(report.behind.is_empty(), "{report:?}");
    assert!(entry_of(dir.path(), PRICE).behind.is_empty());
}

#[test]
fn a_new_way_of_writing_the_facts_keeps_the_explanation() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    let before = read(&vault, PRICE);
    // As after an update of CodeWiki that writes the facts otherwise: the
    // note was made from another input than a run would use now.
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(PRICE).unwrap().id.clone();
    meta.notes.get_mut(&id).unwrap().input_hash = "written by an older version".into();
    meta.save(&vault).unwrap();

    let report = run(dir.path());
    assert_eq!(report.merged, [PRICE], "{report:?}");
    assert_eq!(read(&vault, PRICE), before);
    let entry = entry_of(dir.path(), PRICE);
    assert!(entry.explained.is_some() && entry.behind.is_empty());
    assert!(report.behind.is_empty());
    assert!(vault.join("01-Core/engine/Price.openui").exists());
    assert!(run(dir.path()).merged.is_empty());
}

#[test]
fn an_explained_note_that_is_deleted_is_written_by_rules_again() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    fs::remove_file(vault.join(PRICE)).unwrap();
    let report = run(dir.path());
    assert!(report.written.iter().any(|p| p == PRICE), "{report:?}");
    let note = read(&vault, PRICE);
    assert!(!note.contains(PRICE_WORKS) && !note.contains("## Gotchas"));
    let entry = entry_of(dir.path(), PRICE);
    assert_eq!(entry.explained, None);
    assert_eq!(entry.model, None);
    assert!(entry.behind.is_empty());
    // Its pictures explained text that is gone.
    assert_eq!(entry.illustration, None);
    assert!(!vault.join("01-Core/engine/Price.openui").exists());
}

#[test]
fn an_explained_note_changed_by_hand_gets_a_proposal_with_the_explanation() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    let edited =
        read(&vault, PRICE).replace(PRICE_GOTCHA, &format!("{PRICE_GOTCHA}\n- My own warning."));
    write(&vault, PRICE, &edited);
    assert!(run(dir.path()).proposed.is_empty());

    change_the_price_comment(dir.path());
    let report = run(dir.path());
    assert_eq!(report.proposed, [PRICE], "{report:?}");
    assert!(report.merged.is_empty());
    assert_eq!(read(&vault, PRICE), edited, "the note is untouched");

    let pending = proposal::list(&vault).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].kind, cw_vault::ProposalKind::Sync);
    let proposed = proposal::proposed_text(&vault, &pending[0].id).unwrap();
    // The new fact, the agent's words and the owner's own line.
    assert!(proposed.contains("of one cent"), "{proposed}");
    assert!(proposed.contains(PRICE_WORKS));
    assert!(proposed.contains("- My own warning."));
    // The explanation is behind, whoever edited the note. It is told apart
    // from the notes that wait for an agent: this one is its owner's.
    assert_eq!(report.behind_edited, [PRICE]);
    assert!(report.behind.is_empty(), "{report:?}");
}

#[test]
fn an_input_change_the_note_does_not_show_queues_no_proposal() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    let edited =
        read(&vault, PRICE).replace(PRICE_GOTCHA, &format!("{PRICE_GOTCHA}\n- My own warning."));
    write(&vault, PRICE, &edited);
    assert!(run(dir.path()).proposed.is_empty());
    let before = entry_of(dir.path(), PRICE);

    // As after an update of CodeWiki that hashes the input otherwise: the
    // note's input hash differs, the facts it prints do not.
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(PRICE).unwrap().id.clone();
    meta.notes.get_mut(&id).unwrap().input_hash = "written by an older version".into();
    meta.save(&vault).unwrap();

    let report = run(dir.path());
    assert!(report.proposed.is_empty(), "{report:?}");
    assert!(report.merged.is_empty() && report.written.is_empty());
    assert!(proposal::list(&vault).unwrap().is_empty());
    assert_eq!(read(&vault, PRICE), edited, "the note is untouched");
    // Still its owner's note, with the input recorded.
    let entry = entry_of(dir.path(), PRICE);
    assert_eq!(entry.body_hash, before.body_hash);
    assert_eq!(entry.input_hash, before.input_hash);

    let again = run(dir.path());
    assert!(again.proposed.is_empty(), "{again:?}");
    assert!(again.merged.is_empty() && again.written.is_empty());
    assert!(proposal::list(&vault).unwrap().is_empty());
    assert_eq!(read(&vault, PRICE), edited);
    assert_eq!(entry_of(dir.path(), PRICE), entry);
}

#[test]
fn a_link_of_the_agents_to_a_note_that_is_gone_becomes_plain_words() {
    let dir = fixture();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    let book = "01-Core/engine/OrderBook.md";
    explain(
        dir.path(),
        book,
        &[(
            "How it works",
            "The book holds one [[Price]], the best one. See [[Pricing Module|the price rules]].",
        )],
        "",
    );
    // The price type and its module go; the book stays.
    fs::remove_file(dir.path().join("crates/engine/src/pricing.rs")).unwrap();
    write(
        dir.path(),
        "crates/engine/src/lib.rs",
        "//! Order matching engine.\npub mod book;\n",
    );
    write(
        dir.path(),
        "crates/engine/src/book.rs",
        "//! The order book.\n\n/// Holds resting orders.\npub struct OrderBook;\n",
    );
    write(dir.path(), "crates/cli/src/main.rs", "fn main() {}\n");
    let report = run(dir.path());
    assert_eq!(report.merged, [book], "{report:?}");
    let note = read(&vault, book);
    assert!(
        note.contains("The book holds one Price, the best one. See the price rules."),
        "{note}"
    );
    // No link of the vault leads nowhere.
    assert_eq!(report.link_rate, 1.0);
    // An agent must look again: the file changed, and so did its own text.
    assert_eq!(
        entry_of(dir.path(), book).behind,
        [
            "crates/engine/src/book.rs changed",
            "a note it linked was removed: `Price`",
            "a note it linked was removed: `Pricing Module`"
        ]
    );
}

#[test]
fn text_of_a_section_the_kind_lost_moves_and_its_picture_goes() {
    let dir = explained_price();
    let vault = dir.path().join("obsidian");
    // As an older version left the note: a section this kind of note has
    // no more, with a picture of its own.
    let old = read(&vault, PRICE).replace(
        "## Gotchas",
        "## Design notes\n\nTicks keep the arithmetic exact.\n\n## Gotchas",
    );
    write(&vault, PRICE, &old);
    let pictures = format!(
        "{PRICE_PICTURE}\n# section: Design notes\nroot = Picture([c])\nc = Callout(\"Exact.\")\n"
    );
    write(&vault, "01-Core/engine/Price.openui", &pictures);
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(PRICE).unwrap().id.clone();
    let entry = meta.notes.get_mut(&id).unwrap();
    entry.body_hash = cw_vault::body_hash(&old);
    entry.input_hash = "written by an older version".into();
    entry
        .explained
        .as_mut()
        .unwrap()
        .sections
        .push("Design notes".into());
    meta.save(&vault).unwrap();

    let report = run(dir.path());
    assert_eq!(report.merged, [PRICE], "{report:?}");
    let note = read(&vault, PRICE);
    assert!(!note.contains("## Design notes"), "{note}");
    // Kept, under the first section the agent wrote.
    assert!(
        note.contains(&format!(
            "## How it works\n\n{PRICE_WORKS}\n\nTicks keep the arithmetic exact.\n"
        )),
        "{note}"
    );
    assert_eq!(read(&vault, "01-Core/engine/Price.openui"), PRICE_PICTURE);
    let entry = entry_of(dir.path(), PRICE);
    assert_eq!(
        entry.explained.clone().unwrap().sections,
        ["How it works", "Gotchas"]
    );
    assert_eq!(report.behind, [PRICE]);
    assert_eq!(entry.behind.len(), 1, "{:?}", entry.behind);
    assert!(
        entry.behind[0].starts_with("the section `Design notes` is no section"),
        "{:?}",
        entry.behind
    );
    // The reason stays until an agent writes the note again.
    let again = run(dir.path());
    assert!(again.merged.is_empty(), "{again:?}");
    assert_eq!(entry_of(dir.path(), PRICE).behind, entry.behind);
}

/// A crate whose every public type has three methods, so each one is worth
/// a note and only the limit of notes for one crate leaves any out.
fn crate_of_types(names: &[&str]) -> String {
    let mut lib = String::from("//! Many types.\n");
    for name in names {
        lib.push_str(&format!(
            "\n/// The type {name}.\npub struct {name};\n\nimpl {name} {{\n    /// One.\n    pub fn one(&self) {{}}\n    /// Two.\n    pub fn two(&self) {{}}\n    /// Three.\n    pub fn three(&self) {{}}\n}}\n"
        ));
    }
    lib
}

fn type_note(root: &Path, name: &str) -> Option<String> {
    VaultMeta::load(&root.join("obsidian"))
        .unwrap()
        .notes
        .get(&format!("type:many::{name}"))
        .map(|entry| entry.path.clone())
}

#[test]
fn an_explained_note_keeps_its_place_when_the_ranking_would_drop_it() {
    let twelve: Vec<String> = (1..=12).map(|n| format!("T{n:02}")).collect();
    let mut names: Vec<&str> = twelve.iter().map(String::as_str).collect();
    let (_dir, root) = named_repo("many", &[("Cargo.toml", "[package]\nname = \"many\"\n")]);
    write(&root, "src/lib.rs", &crate_of_types(&names));
    run(&root);
    let explained = type_note(&root, "T12").expect("the twelfth type has a note");
    let plain = type_note(&root, "T11").expect("the eleventh type has a note");
    explain(
        &root,
        &explained,
        &[("How it works", "It does one, two and three.")],
        "",
    );

    // Two more types that sort before the others: twelve notes are the
    // limit, so the last two of the ranking lose their place.
    names.splice(0..0, ["A01", "A02"]);
    write(&root, "src/lib.rs", &crate_of_types(&names));
    let report = run(&root);

    let vault = root.join("obsidian");
    assert!(type_note(&root, "A01").is_some() && type_note(&root, "A02").is_some());
    assert_eq!(
        type_note(&root, "T12").as_deref(),
        Some(explained.as_str()),
        "an explained note stays while its type exists: {report:?}"
    );
    assert!(
        read(&vault, &explained).contains("It does one, two and three."),
        "with its explanation"
    );
    assert!(
        type_note(&root, "T11").is_none() && !vault.join(&plain).exists(),
        "a note nobody explained follows the ranking: {report:?}"
    );
    assert!(report.removed.contains(&plain), "{report:?}");
    // The ranking is not asked again: the note stays on every later run.
    let again = run(&root);
    assert!(again.removed.is_empty(), "{again:?}");
    assert!(type_note(&root, "T12").is_some());
}

/// Source text of `n` lines.
fn lines_of(n: usize) -> String {
    (1..=n).map(|i| format!("// line {i}\n")).collect()
}

/// A Swift repository with an AXAML front, laid out like a .NET solution.
fn swift_axaml_repo() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "sampleapp",
        &[
            ("SampleApp.slnx", "<Solution />\n"),
            ("README.md", "# Sample app\n"),
            ("src/App/Program.swift", &lines_of(12)),
            ("src/App/ViewModels/MainVm.swift", &lines_of(7)),
            ("src/App/Views/Main.axaml", &lines_of(30)),
            ("src/App/Views/Main.axaml.swift", &lines_of(9)),
            ("src/App/Views/Settings.axaml", &lines_of(21)),
            ("src/Core/Engine.swift", &lines_of(40)),
            ("src/Core/Models/Order.swift", &lines_of(15)),
            ("src/Core/Models/Trade.swift", &lines_of(11)),
            ("src/Core/Models/Fill.swift", &lines_of(5)),
            ("tests/Core.Tests/EngineTests.swift", &lines_of(20)),
            ("tests/Core.Tests/OrderTests.swift", &lines_of(10)),
            ("tests/Core.Tests/TradeTests.swift", &lines_of(8)),
        ],
    )
}

#[test]
fn a_swift_axaml_repository_is_mapped_at_file_level() {
    let (_dir, root) = swift_axaml_repo();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/app/App.md",
            "01-Core/core/Core.md",
            "01-Core/core-tests/Core.Tests.md",
            "01-Core/app/views/Views Folder.md",
            "01-Core/core/models/Models Folder.md",
            "01-Core/_index.md",
            "01-Core/app/views/_index.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    for id in [
        "unit:src-app",
        "unit:src-core",
        "unit:tests-core-tests",
        "dir:src/App/Views",
        "dir:src/Core/Models",
    ] {
        let entry = meta.notes.get(id).unwrap_or_else(|| panic!("no {id}"));
        assert!(entry.kind.explainable(), "{id}");
    }
    // A folder of fewer than three files has no note of its own.
    assert!(!meta.notes.contains_key("dir:src/App/ViewModels"));

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "**sampleapp** is a Swift and AXAML codebase of 6 folders and 12 source files, mapped at file level: CodeWiki has no parser for Swift and AXAML yet."
        ),
        "{home}"
    );
    assert!(!home.contains("no code in a language"), "{home}");
    assert!(home.contains("[[01-Core/app/_index|App/]]"), "{home}");

    let views = read(&vault, "01-Core/app/views/Views Folder.md");
    assert!(
        views.contains("- `Main.axaml` — AXAML, 30 lines\n")
            && views.contains("- `Main.axaml.swift` — Swift, 9 lines\n")
            && views.contains("- `Settings.axaml` — AXAML, 21 lines\n"),
        "{views}"
    );
    assert!(
        views.contains("3 source files") && views.contains("60 lines"),
        "{views}"
    );
    assert!(views.contains("[[App]]"), "{views}");
    // Only facts that never change by themselves: no symbols, no links
    // between code, no git numbers.
    assert!(
        !views.contains("## Depends on")
            && !views.contains("## Used by")
            && !views.contains("commit"),
        "{views}"
    );
    // The sources of a note are the files of its folder.
    let entry = &meta.notes["dir:src/App/Views"];
    let mut sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    sources.sort();
    assert_eq!(
        sources,
        [
            "src/App/Views/Main.axaml",
            "src/App/Views/Main.axaml.swift",
            "src/App/Views/Settings.axaml"
        ]
    );

    // The unit note holds what no folder note holds, and links the folders.
    let app = read(&vault, "01-Core/app/App.md");
    assert!(app.contains("[[Views Folder]]"), "{app}");
    assert!(
        app.contains("- `Program.swift` — Swift, 12 lines\n")
            && app.contains("- `ViewModels/MainVm.swift` — Swift, 7 lines\n"),
        "{app}"
    );
    let core_index = read(&vault, "01-Core/_index.md");
    assert!(
        core_index.contains("Projects and folders of source files"),
        "{core_index}"
    );
}

#[test]
fn a_flat_repository_with_two_unmapped_languages_has_one_unit() {
    let (_dir, root) = named_repo(
        "gateway",
        &[
            ("main.rb", &lines_of(10)),
            ("server.rb", &lines_of(20)),
            ("handler.rb", &lines_of(30)),
            ("db/schema.sql", &lines_of(4)),
            ("db/seed.sql", &lines_of(5)),
            ("db/views.sql", &lines_of(6)),
            ("go.mod", "module gateway\n"),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let units: Vec<&str> = meta
        .notes
        .keys()
        .filter(|id| id.starts_with("unit:"))
        .map(String::as_str)
        .collect();
    assert_eq!(units, ["unit:root-files"]);
    assert!(meta.notes.contains_key("dir:db"));
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains(
            "is a Ruby and SQL codebase of 2 folders and 6 source files, mapped at file level: CodeWiki has no parser for Ruby and SQL yet."
        ),
        "{home}"
    );
    let unit = read(&vault, "01-Core/gateway/gateway.md");
    assert!(
        unit.contains("- `main.rb` — Ruby, 10 lines\n") && unit.contains("[[Db Folder]]"),
        "{unit}"
    );
}

#[test]
fn a_mixed_repository_keeps_its_rust_notes_and_gains_file_level_ones() {
    let dir = fixture();
    let r = dir.path();
    run(r);
    let vault = r.join("obsidian");
    let before: Vec<(String, String)> = [
        "01-Core/engine/engine.md",
        "01-Core/engine/OrderBook.md",
        "01-Core/engine/Price.md",
        "01-Core/cli/cli.md",
        "00-Architecture/Crate Dependency Flow.md",
        "05-Operations/Build and Test.md",
    ]
    .iter()
    .map(|p| (p.to_string(), read(&vault, p)))
    .collect();

    write(r, "scripts/build.sh", &lines_of(3));
    write(r, "scripts/test.sh", &lines_of(4));
    write(r, "scripts/release.ps1", &lines_of(5));
    let report = run(r);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
    let again = run(r);
    assert!(again.written.is_empty(), "{:?}", again.written);

    for (path, text) in &before {
        assert_eq!(&read(&vault, path), text, "{path} changed");
    }
    let meta = VaultMeta::load(&vault).unwrap();
    assert!(meta.notes.contains_key("dir:scripts"));
    assert!(meta.notes.contains_key("unit:root-files"));
    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("is a Rust codebase of 2 crates and"),
        "{home}"
    );
    assert!(
        home.contains("3 source files in Shell and PowerShell are mapped at file level: CodeWiki has no parser for them yet."),
        "{home}"
    );
}

#[test]
fn a_few_stray_files_next_to_mapped_code_get_no_notes() {
    let dir = fixture();
    let r = dir.path();
    write(r, "assets/site.css", &lines_of(3));
    write(r, "scripts/run.sh", &lines_of(3));
    run_settled(r);
    let meta = VaultMeta::load(&r.join("obsidian")).unwrap();
    assert!(
        !meta
            .notes
            .keys()
            .any(|id| id.starts_with("unit:") || id.starts_with("dir:")),
        "{:?}",
        meta.notes.keys().collect::<Vec<_>>()
    );
}

#[test]
fn small_folders_roll_up_into_the_note_of_their_parent() {
    let (_dir, root) = named_repo(
        "ui",
        &[
            ("src/App/Views/Main.axaml", &lines_of(3)),
            ("src/App/Views/Side.axaml", &lines_of(3)),
            ("src/App/Views/Controls/Button.axaml", &lines_of(3)),
            ("src/App/Views/Controls/Deep/Knob.axaml", &lines_of(3)),
            ("src/App/Program.swift", &lines_of(3)),
            ("src/App/Other/One.swift", &lines_of(3)),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let folders: Vec<&str> = meta
        .notes
        .keys()
        .filter(|id| id.starts_with("dir:"))
        .map(String::as_str)
        .collect();
    assert_eq!(folders, ["dir:src/App/Views"]);
    let views = read(&vault, "01-Core/app/views/Views Folder.md");
    assert!(
        views.contains("- `Controls/Button.axaml` — AXAML, 3 lines\n")
            && views.contains("- `Controls/Deep/Knob.axaml` — AXAML, 3 lines\n"),
        "{views}"
    );
    let app = read(&vault, "01-Core/app/App.md");
    assert!(
        app.contains("- `Other/One.swift` — Swift, 3 lines\n"),
        "{app}"
    );
}

#[test]
fn an_explained_folder_note_keeps_its_place_when_the_ranking_would_drop_it() {
    let folders = |from: usize, to: usize| -> Vec<(String, String)> {
        (from..=to)
            .flat_map(|n| ["a", "b", "c"].map(|f| (format!("d{n:03}/{f}.swift"), lines_of(n))))
            .collect()
    };
    let (_dir, root) = named_repo("many", &[]);
    for (path, text) in folders(1, 300) {
        write(&root, &path, &text);
    }
    run(&root);
    let vault = root.join("obsidian");
    let path_of = |id: &str| {
        VaultMeta::load(&vault)
            .unwrap()
            .notes
            .get(id)
            .map(|e| e.path.clone())
    };
    let smallest = path_of("dir:d001").expect("the smallest folder has a note");
    let next = path_of("dir:d002").expect("the next folder has a note");
    explain(
        &root,
        &smallest,
        &[("How it works", "It holds three tiny files.")],
        "",
    );

    for (path, text) in folders(301, 302) {
        write(&root, &path, &text);
    }
    let report = run(&root);
    assert!(path_of("dir:d301").is_some() && path_of("dir:d302").is_some());
    assert_eq!(
        path_of("dir:d001").as_deref(),
        Some(smallest.as_str()),
        "{report:?}"
    );
    assert!(
        read(&vault, &smallest).contains("It holds three tiny files."),
        "with its explanation"
    );
    assert!(
        path_of("dir:d002").is_none() && !vault.join(&next).exists(),
        "a note nobody explained follows the ranking: {report:?}"
    );
    assert!(report.removed.contains(&next), "{report:?}");
    let again = run(&root);
    assert!(again.removed.is_empty(), "{again:?}");
    assert!(path_of("dir:d001").is_some());
}

#[test]
fn a_repository_of_documents_alone_keeps_the_old_sentence() {
    let (_dir, root) = named_repo(
        "papers",
        &[
            ("README.md", "# Papers\n"),
            ("notes/a.json", "{}\n"),
            ("notes/b.yaml", "a: 1\n"),
            ("notes/c.toml", "a = 1\n"),
            ("notes/d.txt", "text\n"),
            ("Cargo.lock", "# lock\n"),
            ("img/logo.png", "png"),
        ],
    );
    run_settled(&root);
    let home = read(&root.join("obsidian"), "_HOME.md");
    assert!(
        home.contains("is a repository of 7 files with no code in a language CodeWiki maps."),
        "{home}"
    );
    let meta = VaultMeta::load(&root.join("obsidian")).unwrap();
    assert!(!meta.notes.keys().any(|id| id.starts_with("unit:")));
}

#[test]
fn a_csharp_solution_gets_a_full_vault() {
    let (_dir, root) = named_repo(
        "ledger",
        &[
            ("Ledger.slnx", "<Solution />\n"),
            (
                "global.json",
                "{ \"sdk\": { \"version\": \"10.0.100\" } }\n",
            ),
            (
                "Directory.Packages.props",
                "<Project><ItemGroup>\n  <PackageVersion Include=\"Serilog\" Version=\"4.2.0\" />\n  <PackageVersion Include=\"xunit.v3\" Version=\"3.2.2\" />\n  <PackageVersion Include=\"Microsoft.NET.Test.Sdk\" Version=\"18.0.0\" />\n</ItemGroup></Project>\n",
            ),
            (
                "src/Ledger/Ledger.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><Description>Double-entry bookkeeping.</Description></PropertyGroup>\n  <ItemGroup><PackageReference Include=\"Serilog\" /></ItemGroup>\n</Project>\n",
            ),
            (
                "src/Ledger/packages.lock.json",
                "{\"version\": 2, \"dependencies\": {\"net10.0\": {\"Serilog\": {\"type\": \"Direct\", \"resolved\": \"4.2.1\"}}}}\n",
            ),
            (
                "src/Ledger/Accounts/INamed.cs",
                "namespace Acme.Ledger.Accounts;\n\n/// <summary>Anything with a display name.</summary>\npublic interface INamed\n{\n    /// <summary>The name shown to people.</summary>\n    string Name();\n}\n",
            ),
            (
                "src/Ledger/Accounts/Account.cs",
                "using Serilog;\n\nnamespace Acme.Ledger.Accounts;\n\n/// <summary>A place where money is kept.</summary>\npublic partial class Account : INamed\n{\n    private readonly string _name;\n\n    public Account(string name)\n    {\n        _name = name;\n    }\n\n    public string Name() => _name;\n\n    public string Describe()\n    {\n        Log.Information(\"describing\");\n        return Name().ToUpperInvariant();\n    }\n}\n",
            ),
            (
                "src/Ledger/Accounts/Account.Totals.cs",
                "namespace Acme.Ledger.Accounts;\n\npublic partial class Account\n{\n    public decimal Total() => 0m;\n}\n",
            ),
            (
                "src/Ledger/Accounts/Vault.cs",
                "using Serilog;\n\nnamespace Acme.Ledger.Accounts;\n\npublic class Vault : INamed\n{\n    public string Name() => \"vault\";\n\n    public void Open()\n    {\n        Log.Information(\"open\");\n    }\n}\n",
            ),
            (
                "src/Ledger.Cli/Ledger.Cli.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><OutputType>Exe</OutputType></PropertyGroup>\n  <ItemGroup><ProjectReference Include=\"..\\Ledger\\Ledger.csproj\" /></ItemGroup>\n</Project>\n",
            ),
            (
                "src/Ledger.Cli/Program.cs",
                "using Acme.Ledger.Accounts;\n\nnamespace Acme.Ledger.Cli;\n\ninternal static class Program\n{\n    public static int Main(string[] args)\n    {\n        var account = new Account(\"cash\");\n        System.Console.WriteLine(account.Describe());\n        new Vault().Open();\n        return 0;\n    }\n}\n",
            ),
            (
                "tests/Ledger.Tests/Ledger.Tests.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    <ProjectReference Include=\"..\\..\\src\\Ledger\\Ledger.csproj\" />\n    <PackageReference Include=\"Microsoft.NET.Test.Sdk\" />\n    <PackageReference Include=\"xunit.v3\" />\n  </ItemGroup>\n</Project>\n",
            ),
            (
                "tests/Ledger.Tests/AccountTests.cs",
                "using Acme.Ledger.Accounts;\nusing Xunit;\n\nnamespace Acme.Ledger.Tests;\n\npublic class AccountTests\n{\n    [Fact]\n    public void Describes() => Assert.Equal(\"CASH\", new Account(\"cash\").Describe());\n}\n",
            ),
        ],
    );
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/ledger/Ledger.md",
            "01-Core/ledger-cli/Ledger.Cli.md",
            "01-Core/ledger-tests/Ledger.Tests.md",
            "01-Core/ledger/Account.md",
            "03-Integrations/Serilog.md",
            "04-Patterns/Implementing INamed Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**ledger** is a C# codebase of 3 projects and 13 source files."),
        "{home}"
    );
    assert!(
        home.contains("C# project `Ledger` with 1 module.")
            || home.contains("Double-entry bookkeeping."),
        "{home}"
    );

    // A partial class is one type, with the comment of the part that has one.
    let account = read(&vault, "01-Core/ledger/Account.md");
    assert!(
        account.contains("> A place where money is kept.")
            && account.contains("`public partial class Account : INamed`")
            && account.contains("`public decimal Total()`"),
        "{account}"
    );
    assert_eq!(account.matches("# Account\n").count(), 1);

    // The project's description, its package with the version it asked for
    // and the version the lock file pins, and its test project told apart.
    let ledger = read(&vault, "01-Core/ledger/Ledger.md");
    assert!(ledger.contains("> Double-entry bookkeeping."), "{ledger}");
    assert!(
        ledger.contains("- `src/Ledger/Ledger.csproj` — C# project")
            && ledger.contains("- `Directory.Packages.props` — central NuGet package versions"),
        "{ledger}"
    );
    let tests = read(&vault, "01-Core/ledger-tests/Ledger.Tests.md");
    assert!(
        tests.contains("> C# test project `Ledger.Tests` with"),
        "{tests}"
    );
    let serilog = read(&vault, "03-Integrations/Serilog.md");
    assert!(
        serilog.contains("version `4.2.0`, locked `4.2.1`")
            && serilog.contains("`src/Ledger/Ledger.csproj`"),
        "{serilog}"
    );
    assert!(serilog.contains("imported by 2 source files"), "{serilog}");

    // The pattern stub is C#, an interface member made public.
    let pattern = read(&vault, "04-Patterns/Implementing INamed Pattern.md");
    assert!(
        pattern.contains(
            "```csharp\nclass NewType : INamed {\n    public string Name() {\n        throw new NotImplementedException();\n    }\n}\n```"
        ),
        "{pattern}"
    );

    // The commands of the solution, and the entry that runs.
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `Ledger.slnx` — solution")
            && ops.contains("- `global.json` — .NET SDK version")
            && ops.contains("- `src/Ledger/Ledger.csproj` — C# project"),
        "{ops}"
    );
    assert!(
        ops.contains(
            "```sh\ndotnet build Ledger.slnx\ndotnet test Ledger.slnx\ndotnet run --project src/Ledger.Cli/Ledger.Cli.csproj\n```"
        ),
        "{ops}"
    );
    assert!(
        ops.contains("[[Ledger.Cli]] — runs from `Program.Main`"),
        "{ops}"
    );

    // Code of a test project has no note of its own.
    assert!(
        !meta
            .notes
            .contains_key("type:Acme::Ledger::Tests::AccountTests")
    );
    let flow = read(&vault, "00-Architecture/Package Dependency Flow.md");
    assert!(
        flow.contains("Rust crates and C# projects declare their dependencies"),
        "{flow}"
    );
}

#[test]
fn csharp_notes_of_a_repository_with_a_global_namespace_file_name_it_by_its_folder() {
    let (_dir, root) = named_repo(
        "tool",
        &[
            ("Tool.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />\n"),
            (
                "Program.cs",
                "var greeting = Greeter.Hello(\"world\");\nSystem.Console.WriteLine(greeting);\n",
            ),
            (
                "Greeter.cs",
                "public static class Greeter\n{\n    public static string Hello(string who) => $\"hello {who}\";\n}\n",
            ),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    assert!(
        meta.notes.contains_key("crate:tool"),
        "{:?}",
        meta.notes.keys().collect::<Vec<_>>()
    );
    let unit = read(&vault, "01-Core/tool/Tool.md");
    assert!(unit.contains("Runs from `Program.cs`"), "{unit}");
}

fn go_ledger() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "ledger",
        &[
            (
                "go.mod",
                "module github.com/acme/ledger\n\ngo 1.22\n\nrequire (\n\tgithub.com/spf13/cobra v1.8.0\n\tgolang.org/x/sync v0.7.0 // indirect\n)\n",
            ),
            (
                "go.sum",
                "github.com/spf13/cobra v1.8.0 h1:abc=\ngithub.com/spf13/cobra v1.8.0/go.mod h1:def=\n",
            ),
            (
                "ledger.go",
                "// Package ledger keeps double-entry books.\npackage ledger\n\nimport \"github.com/acme/ledger/internal/accounts\"\n\n// Open starts a book with one account.\nfunc Open(name string) *accounts.Account {\n\treturn accounts.New(name)\n}\n",
            ),
            (
                "internal/accounts/accounts.go",
                "// Package accounts holds the places money is kept.\npackage accounts\n\nimport (\n\t\"fmt\"\n\n\t\"github.com/spf13/cobra\"\n)\n\n// Named is anything with a display name.\ntype Named interface {\n\t// Name is the name shown to people.\n\tName() string\n}\n\n// Account is a place where money is kept.\ntype Account struct {\n\tname string\n}\n\nvar _ Named = (*Account)(nil)\n\n// New makes an account.\nfunc New(name string) *Account { return &Account{name: name} }\n\n// Name returns the account's name.\nfunc (a *Account) Name() string { return a.name }\n\n// Describe says what the account is.\nfunc (a *Account) Describe() string {\n\tcmd := &cobra.Command{Use: a.Name()}\n\treturn fmt.Sprintf(\"%s %s\", cmd.Use, a.Name())\n}\n",
            ),
            (
                "internal/accounts/vault.go",
                "package accounts\n\nimport \"github.com/spf13/cobra\"\n\n// Vault is a locked account.\ntype Vault struct{ Account }\n\nvar _ Named = Vault{}\n\n// Open unlocks the vault.\nfunc (v *Vault) Open() string {\n\t_ = cobra.Command{}\n\treturn v.Describe()\n}\n",
            ),
            (
                "internal/accounts/accounts_test.go",
                "package accounts\n\nimport \"testing\"\n\nfunc TestDescribe(t *testing.T) {\n\tif New(\"cash\").Describe() == \"\" {\n\t\tt.Fatal(\"empty\")\n\t}\n}\n\nfunc BenchmarkNew(b *testing.B) { New(\"x\") }\n",
            ),
            (
                "internal/accounts/external_test.go",
                "package accounts_test\n\nimport (\n\t\"testing\"\n\n\t\"github.com/acme/ledger/internal/accounts\"\n)\n\nfunc TestName(t *testing.T) { _ = accounts.New(\"a\").Name() }\n",
            ),
            (
                "internal/pb/ledger.pb.go",
                "// Code generated by protoc-gen-go. DO NOT EDIT.\n\npackage pb\n\n// Entry is a ledger line.\ntype Entry struct{ Amount int }\n\nfunc (e *Entry) Reset() {}\n",
            ),
            (
                "cmd/ledger/main.go",
                "package main\n\nimport (\n\t\"fmt\"\n\n\t\"github.com/acme/ledger\"\n)\n\nfunc main() {\n\taccount := ledger.Open(\"cash\")\n\tfmt.Println(account.Describe())\n}\n",
            ),
            (
                "cmd/seed/main.go",
                "package main\n\nimport \"github.com/acme/ledger/internal/accounts\"\n\nfunc main() {\n\taccounts.New(\"seed\")\n}\n",
            ),
            ("vendor/modules.txt", "# github.com/spf13/cobra v1.8.0\n"),
            (
                "vendor/github.com/spf13/cobra/cobra.go",
                "package cobra\n\ntype Command struct{ Use string }\n",
            ),
        ],
    )
}

#[test]
fn a_go_module_gets_a_full_vault() {
    let (_dir, root) = go_ledger();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "00-Architecture/Ledger Startup Flow.md",
            "01-Core/ledger/ledger.md",
            "01-Core/ledger/internal/Account.md",
            "01-Core/ledger/internal/Accounts Module.md",
            "01-Core/ledger/internal/Named.md",
            "03-Integrations/github.com spf13 cobra.md",
            "04-Patterns/Implementing Named Pattern.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**ledger** is a Go codebase of 1 module and 10 source files."),
        "{home}"
    );

    // The unit is the module, named from its path; the package at its root
    // gives the comment, and the `go.mod` is its build file.
    let unit = read(&vault, "01-Core/ledger/ledger.md");
    assert!(
        unit.contains("> Package ledger keeps double-entry books.")
            && unit.contains("- `go.mod` — Go module")
            && unit.contains(
                "Holds 5 packages at the repository root. Runs from `cmd/ledger` and `cmd/seed`."
            ),
        "{unit}"
    );
    // A struct, its methods, the interface it implements by assertion and by
    // embedding.
    let account = read(&vault, "01-Core/ledger/internal/Account.md");
    assert!(
        account.contains("Declared as `type Account struct`.")
            && account
                .contains("- `func (a *Account) Name() string` — Name returns the account's name.")
            && account.contains("Implemented by `Vault`."),
        "{account}"
    );
    let named = read(&vault, "01-Core/ledger/internal/Named.md");
    assert!(
        named.contains("Declared as `type Named interface`.")
            && named.contains("Implemented by [[Account]] and `Vault`."),
        "{named}"
    );

    // The module a package comes from, with the version asked for and the
    // one go.sum holds; the standard library is no integration.
    let cobra = read(&vault, "03-Integrations/github.com spf13 cobra.md");
    assert!(
        cobra.contains("> External package `github.com/spf13/cobra`, imported by 2 source files.")
            && cobra
                .contains("`go.mod` — declares the dependency: version `v1.8.0`, locked `v1.8.0`"),
        "{cobra}"
    );
    assert!(
        !meta
            .notes
            .keys()
            .any(|id| id.starts_with("integration:fmt"))
    );

    // The pattern stub is Go.
    let pattern = read(&vault, "04-Patterns/Implementing Named Pattern.md");
    assert!(
        pattern.contains(
            "```go\ntype NewType struct{}\n\nfunc (t *NewType) Name() string {\n\tpanic(\"not implemented\")\n}\n```"
        ),
        "{pattern}"
    );

    // The commands: the module, its tests, and each program.
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `go.mod` — Go module")
            && ops.contains(
                "```sh\ngo build ./...\ngo test ./...\ngo run ./cmd/ledger\ngo run ./cmd/seed\n```"
            )
            && ops.contains("[[ledger]] — runs from `cmd/ledger`"),
        "{ops}"
    );
    // A program that calls across packages gets a startup flow.
    let flow = read(&vault, "00-Architecture/Ledger Startup Flow.md");
    assert!(
        flow.contains("Call sequence from the `cmd/ledger` entry point of `ledger`")
            && flow.contains("p0->>p1: Describe()"),
        "{flow}"
    );

    // Tests, generated code and the vendored copy have no note of their own.
    let ids: Vec<&String> = meta.notes.keys().collect();
    for gone in ["TestDescribe", "Entry", "pb", "vendor", "cobra::Command"] {
        assert!(
            !ids.iter().any(|id| id.contains(&format!("::{gone}"))
                && (id.starts_with("type:") || id.starts_with("mod:"))),
            "{gone} in {ids:?}"
        );
    }
    assert!(
        !meta.notes.values().any(|e| e.path.contains("vendor")),
        "{ids:?}"
    );
}

#[test]
fn a_go_workspace_has_a_flow_between_its_modules() {
    let (_dir, root) = named_repo(
        "shop",
        &[
            ("go.work", "go 1.22\n\nuse (\n\t./api\n\t./shared\n)\n"),
            ("shared/go.mod", "module example.com/shared\n\ngo 1.22\n"),
            (
                "shared/shared.go",
                "// Package shared holds what the services have in common.\npackage shared\n\n// Greet says hello.\nfunc Greet(who string) string { return \"hello \" + who }\n",
            ),
            (
                "api/go.mod",
                "module example.com/api\n\ngo 1.22\n\nrequire example.com/shared v0.0.0\n\nreplace example.com/shared => ../shared\n",
            ),
            (
                "api/main.go",
                "package main\n\nimport (\n\t\"fmt\"\n\n\t\"example.com/shared\"\n)\n\nfunc main() {\n\tfmt.Println(shared.Greet(\"world\"))\n}\n",
            ),
            (
                "api/main_test.go",
                "package main\n\nimport \"testing\"\n\nfunc TestMain2(t *testing.T) { main() }\n",
            ),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    assert!(meta.notes.contains_key("crate:api") && meta.notes.contains_key("crate:shared"));
    let flow = read(&vault, "00-Architecture/Package Dependency Flow.md");
    assert!(
        flow.contains("Go modules declare their dependencies") && flow.contains("n0 --> n1"),
        "{flow}"
    );
    let api = read(&vault, "01-Core/api/api.md");
    assert!(
        api.contains("- `api/go.mod` — Go module") && api.contains("- `go.work` — Go workspace"),
        "{api}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains(
            "```sh\ngo build -C api ./...\ngo test -C api ./...\ngo run -C api .\ngo build -C shared ./...\n```"
        ),
        "{ops}"
    );
}

fn c_project() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "tinyc",
        &[
            (
                "CMakeLists.txt",
                "cmake_minimum_required(VERSION 3.20)\nproject(tinyc)\nfind_package(ZLIB 1.2 REQUIRED)\nadd_library(tiny src/buf.c src/util.c)\ntarget_include_directories(tiny PUBLIC include)\nadd_executable(tinyc src/main.c)\ntarget_link_libraries(tinyc tiny)\nenable_testing()\nadd_test(NAME smoke COMMAND tinyc)\n",
            ),
            (
                "include/tiny/buf.h",
                "#ifndef TINY_BUF_H\n#define TINY_BUF_H\n\n#include <stddef.h>\n\n/** The most a buffer holds. */\n#define BUF_MAX 4096\n\n/* A growable byte buffer. */\ntypedef struct buf {\n    char *data;\n    size_t len;\n} buf_t;\n\n/* Make an empty buffer. */\nbuf_t *buf_new(void);\n/* Append bytes; returns how many were kept. */\nsize_t buf_push(buf_t *b, const char *bytes, size_t n);\n\n#endif\n",
            ),
            (
                "include/tiny/util.h",
                "#ifndef TINY_UTIL_H\n#define TINY_UTIL_H\n\n/* The smaller of two numbers. */\nint util_min(int a, int b);\n\n#endif\n",
            ),
            (
                "src/buf.c",
                "#include \"tiny/buf.h\"\n#include \"tiny/util.h\"\n#include <stdlib.h>\n#include <zlib.h>\n\nbuf_t *buf_new(void) {\n    buf_t *b = malloc(sizeof *b);\n    b->len = 0;\n    return b;\n}\n\nsize_t buf_push(buf_t *b, const char *bytes, size_t n) {\n    size_t kept = util_min((int)n, BUF_MAX);\n    b->len += kept;\n    (void)crc32(0L, 0, 0);\n    return kept;\n}\n",
            ),
            (
                "src/util.c",
                "#include \"tiny/util.h\"\n\nint util_min(int a, int b) { return a < b ? a : b; }\n",
            ),
            (
                "src/main.c",
                "#include \"tiny/buf.h\"\n\nint main(int argc, char **argv) {\n    buf_t *b = buf_new();\n    buf_push(b, \"hi\", 2);\n    return 0;\n}\n",
            ),
        ],
    )
}

#[test]
fn a_c_project_gets_a_full_vault() {
    let (_dir, root) = c_project();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "00-Architecture/tinyc Startup Flow.md",
            "01-Core/tiny/tiny.md",
            "01-Core/tiny/Buf Module.md",
            "01-Core/tiny/buf_t.md",
            "01-Core/tinyc/tinyc.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**tinyc** is a C codebase of 2 projects and 6 source files."),
        "{home}"
    );
    assert!(
        home.contains("- [[01-Core/tiny/_index|tiny/]] — C project `tiny` with 2 modules."),
        "{home}"
    );

    // A header and its source are one module; what the header documents is
    // listed, and the source is named as the implementation.
    let module = read(&vault, "01-Core/tiny/Buf Module.md");
    assert!(
        module.contains("- `include/tiny/buf.h` — module `tiny::buf`")
            && module.contains("- `src/buf.c` — implementation of module `tiny::buf`")
            && module.contains("- `#define BUF_MAX 4096` — the most a buffer holds.")
            && module.contains(
                "- `size_t buf_push(buf_t *b, const char *bytes, size_t n)` — append bytes; returns how many were kept."
            )
            && module.contains("`buf_push` calls `util_min` in [[tiny]]."),
        "{module}"
    );
    // The typedef'd struct is one type.
    let buf = read(&vault, "01-Core/tiny/buf_t.md");
    assert!(
        buf.contains("> A growable byte buffer.")
            && buf.contains("Declared as `typedef struct buf { ... } buf_t`."),
        "{buf}"
    );
    // The program, the library it links, and where each runs from.
    let unit = read(&vault, "01-Core/tinyc/tinyc.md");
    assert!(
        unit.contains("> C project `tinyc` with 1 module.")
            && unit.contains("- `CMakeLists.txt` — CMake build")
            && unit.contains("Runs from `main.c`."),
        "{unit}"
    );
    let flow = read(&vault, "00-Architecture/tinyc Startup Flow.md");
    assert!(
        flow.contains("Call sequence from the `main.c` entry point of `tinyc`")
            && flow.contains("p1->>p2: util_min()"),
        "{flow}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `CMakeLists.txt` — CMake build")
            && ops.contains(
                "```sh\ncmake -S . -B build\ncmake --build build\nctest --test-dir build\n```"
            )
            && ops.contains("[[tinyc]] — runs from `main.c`"),
        "{ops}"
    );
    // The standard library is no integration.
    assert!(
        !meta
            .notes
            .keys()
            .any(|id| id.starts_with("integration:stdlib") || id.starts_with("integration:stdio")),
    );
}

fn cpp_project() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "shapes",
        &[
            (
                "CMakeLists.txt",
                "cmake_minimum_required(VERSION 3.20)\nproject(shapes CXX)\nfind_package(GTest REQUIRED)\nadd_library(geometry src/geo/shape.cpp src/geo/circle.cpp)\ntarget_include_directories(geometry PUBLIC src)\nadd_executable(draw src/app/main.cpp)\ntarget_link_libraries(draw geometry)\nadd_executable(geometry_tests tests/circle_test.cpp)\ntarget_link_libraries(geometry_tests geometry GTest::gtest_main)\ninclude(GoogleTest)\ngtest_discover_tests(geometry_tests)\n",
            ),
            (
                "vcpkg.json",
                "{\"name\": \"shapes\", \"dependencies\": [{\"name\": \"gtest\", \"version>=\": \"1.14.0\"}]}",
            ),
            (
                "src/geo/shape.hpp",
                "#pragma once\n\nnamespace geo {\n\n/// Anything with an area that can be drawn.\nclass Shape {\npublic:\n    virtual ~Shape() = default;\n    virtual double area() const = 0;\n    virtual const char* name() const = 0;\n};\n\n}  // namespace geo\n",
            ),
            (
                "src/geo/shape.cpp",
                "#include \"geo/shape.hpp\"\n\nnamespace geo {}\n",
            ),
            (
                "src/geo/circle.hpp",
                "#pragma once\n\n#include \"geo/shape.hpp\"\n\nnamespace geo {\n\n/// A circle of a given radius.\nclass Circle : public Shape {\npublic:\n    explicit Circle(double radius);\n    double area() const override;\n    const char* name() const override { return \"circle\"; }\n    static Circle unit();\n\nprivate:\n    double radius_;\n};\n\ntemplate <typename T>\nT square(T x) { return x * x; }\n\n}  // namespace geo\n",
            ),
            (
                "src/geo/circle.cpp",
                "#include \"geo/circle.hpp\"\n\nnamespace geo {\n\nCircle::Circle(double radius) : radius_(radius) {}\n\ndouble Circle::area() const { return 3.14159 * square(radius_); }\n\nCircle Circle::unit() { return Circle(1.0); }\n\n}  // namespace geo\n",
            ),
            (
                "src/app/main.cpp",
                "#include \"geo/circle.hpp\"\n#include <iostream>\n\nint main() {\n    auto c = geo::Circle::unit();\n    std::cout << c.area() << \"\\n\";\n    return 0;\n}\n",
            ),
            (
                "tests/circle_test.cpp",
                "#include <gtest/gtest.h>\n#include \"geo/circle.hpp\"\n\nTEST(Circle, Area) {\n    geo::Circle c(2.0);\n    EXPECT_GT(c.area(), 12.0);\n}\n\nTEST(Circle, Unit) {\n    EXPECT_EQ(geo::Circle::unit().area(), geo::square(1.0) * 3.14159);\n}\n",
            ),
        ],
    )
}

#[test]
fn a_cpp_project_gets_a_full_vault() {
    let (_dir, root) = cpp_project();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/geometry/geometry.md",
            "01-Core/geometry/Circle Module.md",
            "01-Core/geometry/Circle.md",
            "01-Core/geometry/Shape.md",
            "01-Core/draw/draw.md",
            "05-Operations/Build and Test.md",
        ],
    );
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();

    let home = read(&vault, "_HOME.md");
    assert!(
        home.contains("**shapes** is a C++ codebase of 2 projects and 8 source files."),
        "{home}"
    );
    assert!(
        home.contains(
            "- [[01-Core/geometry/_index|geometry/]] — C++ project `geometry` with 2 modules."
        ),
        "{home}"
    );

    // A class declared in a header and defined in a source: one type, with
    // the methods of both, and the files it stands in.
    let circle = read(&vault, "01-Core/geometry/Circle.md");
    assert!(
        circle.contains("> A circle of a given radius.")
            && circle.contains("- `src/geo/circle.hpp` — definition of `Circle`")
            && circle.contains("- `src/geo/circle.cpp` — implementation of `Circle`")
            && circle.contains("Declared as `class Circle : public Shape`.")
            && circle
                .contains("- `double area() const override` — public method, returns `double`.")
            && circle.contains(
                "- `static Circle unit()` — public method, returns `Circle`; called by `main`."
            ),
        "{circle}"
    );
    // Pure virtual members make an interface, implemented by the subclass.
    let shape = read(&vault, "01-Core/geometry/Shape.md");
    assert!(
        shape.contains("> Anything with an area that can be drawn.")
            && shape.contains("Required and provided methods:")
            && shape
                .contains("- `virtual double area() const = 0` — public method, returns `double`.")
            && shape.contains("Implemented by [[Circle]]."),
        "{shape}"
    );
    // A template function of the header, and the call that finds it.
    let module = read(&vault, "01-Core/geometry/Circle Module.md");
    assert!(
        module.contains("- `src/geo/circle.cpp` — implementation of module `geo::circle`")
            && module.contains("`template <typename T> T square(T x)` — public function, returns `T`; called by `Circle::area`."),
        "{module}"
    );
    // The program's way in, across the units.
    let draw = read(&vault, "01-Core/draw/draw.md");
    assert!(
        draw.contains("> C++ project `draw` with 1 module.")
            && draw.contains("Runs from `main.cpp`.")
            && draw.contains("`main` calls `Circle::unit` in [[Circle]]."),
        "{draw}"
    );
    // The test executable is no unit and has no notes; CTest runs it.
    assert!(!meta.notes.keys().any(|id| id.contains("circle_test")));
    assert!(!meta.notes.keys().any(|id| id == "crate:geometry_tests"));
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("- `vcpkg.json` — vcpkg dependencies")
            && ops.contains(
                "```sh\ncmake -S . -B build\ncmake --build build\nctest --test-dir build\n```"
            )
            && ops.contains("[[draw]] — runs from `main.cpp`"),
        "{ops}"
    );
}

/// A React project: `@/` and `~lib/` aliases of its tsconfig, which extends a
/// preset from `node_modules` and a file, with comments and trailing commas.
fn react_project() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "storefront",
        &[
            (
                "package.json",
                "{\n  \"name\": \"storefront-web\",\n  \"description\": \"The shop front\",\n  \"scripts\": { \"build\": \"vite build\", \"test\": \"vitest run\" },\n  \"dependencies\": { \"react\": \"^18.2.0\" }\n}\n",
            ),
            (
                "tsconfig.json",
                "{\n  // aliases of the app\n  \"extends\": [\"@tsconfig/vite/tsconfig.json\", \"./tsconfig.base.json\"],\n  \"compilerOptions\": {\n    \"paths\": {\n      \"@/*\": [\"./src/*\"], /* the app */\n      \"~lib/*\": [\"./src/lib/*\"],\n    },\n  },\n}\n",
            ),
            (
                "tsconfig.base.json",
                "{ \"compilerOptions\": { \"baseUrl\": \".\", \"strict\": true } }\n",
            ),
            (
                "node_modules/@tsconfig/vite/tsconfig.json",
                "{ \"compilerOptions\": { \"jsx\": \"react-jsx\" } }\n",
            ),
            (
                "src/main.tsx",
                "import { createRoot } from \"react-dom/client\";\nimport { App } from \"@/App\";\n\ncreateRoot(document.body).render(<App />);\n",
            ),
            (
                "src/App.tsx",
                "import React from \"react\";\nimport { CartView } from \"@/components/CartView\";\nimport { shout } from \"~lib/text\";\n\n/** The root component. */\nexport function App() {\n  return <CartView title={shout(\"cart\")} />;\n}\n\nexport function Header() {\n  return <h1>{shout(\"shop\")}</h1>;\n}\n\nexport function Footer() {\n  return <p>bye</p>;\n}\n",
            ),
            (
                "src/components/CartView.tsx",
                "import React from \"react\";\nimport { useCart } from \"@/store/cart\";\n\n/** Shows what is in the cart. */\nexport function CartView(props: { title: string }) {\n  const cart = useCart();\n  return <h1>{props.title}{cart.items.length}</h1>;\n}\n\nexport function CartRow() {\n  return <li>{useCart().items.length}</li>;\n}\n\nexport function CartTotal() {\n  return <b>{useCart().items.length}</b>;\n}\n",
            ),
            (
                "src/store/cart.ts",
                "/** The cart of the visitor. */\nexport function useCart() {\n  return { items: [] as number[] };\n}\n\nexport function addItem(n: number) {\n  return useCart().items.concat(n);\n}\n\nexport function clearCart() {\n  return useCart().items.length;\n}\n",
            ),
            (
                "src/lib/text.ts",
                "export function shout(s: string): string {\n  return s.toUpperCase();\n}\n\nexport function whisper(s: string): string {\n  return s.toLowerCase();\n}\n\nexport function trim(s: string): string {\n  return s.trim();\n}\n",
            ),
        ],
    )
}

#[test]
fn a_react_project_links_its_modules_through_the_aliases_of_its_tsconfig() {
    let (_dir, root) = react_project();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/storefront-web/storefront-web.md",
            "01-Core/storefront-web/components/CartView Module.md",
            "01-Core/storefront-web/store/Cart Module.md",
            "01-Core/storefront-web/lib/Text Module.md",
            "03-Integrations/react.md",
        ],
    );
    let vault = root.join("obsidian");
    // The alias is an edge to a module of the repository, never a package.
    let view = read(
        &vault,
        "01-Core/storefront-web/components/CartView Module.md",
    );
    assert!(view.contains("[[Cart Module]]"), "{view}");
    let app = read(&vault, "01-Core/storefront-web/App Module.md");
    assert!(
        app.contains("[[CartView Module]]") && app.contains("[[Text Module]]"),
        "{app}"
    );
    let integrations: Vec<String> = fs::read_dir(vault.join("03-Integrations"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|name| !name.starts_with('_'))
        .collect();
    assert!(
        integrations
            .iter()
            .all(|name| ["react.md", "react-dom.md"].contains(&name.as_str())),
        "{integrations:?}"
    );
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(
        ops.contains("npm install\nnpm run build\nnpm run test\n"),
        "{ops}"
    );
}

/// A pnpm workspace of two packages; `web` imports `@acme/ui` by name.
fn pnpm_workspace() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "monorepo",
        &[
            (
                "package.json",
                "{ \"name\": \"monorepo\", \"private\": true, \"packageManager\": \"pnpm@9.1.0\" }\n",
            ),
            ("pnpm-workspace.yaml", "packages:\n  - 'packages/*'\n"),
            (
                "pnpm-lock.yaml",
                "lockfileVersion: '9.0'\n\nimporters:\n\n  .: {}\n\n  packages/ui:\n    dependencies:\n      react:\n        specifier: ^18.2.0\n        version: 18.2.0\n\n  packages/web:\n    dependencies:\n      '@acme/ui':\n        specifier: workspace:*\n        version: link:../ui\n      react:\n        specifier: ^18.0.0\n        version: 18.3.1\n\npackages:\n\n  react@18.2.0:\n    resolution: {integrity: x}\n",
            ),
            (
                "node_modules/react/package.json",
                "{ \"name\": \"react\", \"description\": \"React is a JavaScript library for building user interfaces.\" }\n",
            ),
            (
                "packages/ui/package.json",
                "{ \"name\": \"@acme/ui\", \"description\": \"Shared components\", \"main\": \"dist/index.js\", \"scripts\": { \"build\": \"tsc\", \"test\": \"vitest run\" }, \"dependencies\": { \"react\": \"^18.2.0\" } }\n",
            ),
            (
                "packages/ui/src/index.ts",
                "import React from \"react\";\n\n/** A button. */\nexport function Button() {\n  return React.createElement(\"button\");\n}\n",
            ),
            (
                "packages/web/package.json",
                "{ \"name\": \"web\", \"scripts\": { \"build\": \"vite build\", \"start\": \"vite\" }, \"dependencies\": { \"@acme/ui\": \"workspace:*\", \"react\": \"^18.0.0\" } }\n",
            ),
            (
                "packages/web/src/main.ts",
                "import React from \"react\";\nimport { Button } from \"@acme/ui\";\n\nexport function main() {\n  return [React, Button()];\n}\n",
            ),
        ],
    )
}

#[test]
fn a_pnpm_workspace_has_a_unit_for_each_package_and_pnpm_commands() {
    let (_dir, root) = pnpm_workspace();
    run_settled(&root);
    assert_notes(
        &root,
        &[
            "01-Core/acme-ui/@acme ui.md",
            "01-Core/web/web.md",
            "03-Integrations/react.md",
        ],
    );
    let vault = root.join("obsidian");
    // `@acme/ui` is another unit of the repository, not an integration.
    assert!(!vault.join("03-Integrations/acme-ui.md").exists());
    let web = read(&vault, "01-Core/web/web.md");
    assert!(web.contains("[[@acme ui]]"), "{web}");
    let ops = read(&vault, "05-Operations/Build and Test.md");
    assert!(ops.contains("pnpm install --frozen-lockfile\n"), "{ops}");
    assert!(
        ops.contains("pnpm --filter \"@acme/ui\" run build\npnpm --filter \"@acme/ui\" run test\n"),
        "{ops}"
    );
    assert!(
        ops.contains("pnpm --filter web run build\npnpm --filter web run start\n"),
        "{ops}"
    );
    assert!(!ops.contains("npm run"), "{ops}");
    // Each package asks for react by its own range and the lock file pins
    // what each of them gets.
    let react = read(&vault, "03-Integrations/react.md");
    assert!(
        react.contains(
            "- `packages/ui/package.json` — declares the dependency: version `^18.2.0`, locked `18.2.0`"
        ),
        "{react}"
    );
    assert!(
        react.contains(
            "- `packages/web/package.json` — declares the dependency: version `^18.0.0`, locked `18.3.1`"
        ),
        "{react}"
    );
    // Lock files stay apart from the files a note describes.
    assert!(!web.contains("pnpm-lock.yaml"), "{web}");
}

#[test]
fn the_installed_description_of_a_package_reads_through_node_modules() {
    let (_dir, root) = pnpm_workspace();
    run(&root);
    let facts = scan_repo(&root).unwrap();
    let metrics = analyze(&facts);
    let machine = cw_wiki::manifests::Machine::with_cargo_home(&root, None);
    cw_wiki::generate_with(&root, &facts, &metrics, Some("commit-2".into()), &machine).unwrap();
    let react = read(&root.join("obsidian"), "03-Integrations/react.md");
    assert!(
        react.contains("React is a JavaScript library for building user interfaces."),
        "{react}"
    );
}

#[test]
fn yarn_and_bun_projects_print_their_commands_and_locked_versions() {
    let package = "{ \"name\": \"app\", \"scripts\": { \"build\": \"tsc\", \"test\": \"jest\" }, \"dependencies\": { \"express\": \"^4.18.0\" } }\n";
    let source =
        "import express from \"express\";\n\nexport function serve() {\n  return express();\n}\n";
    let other = "import express from \"express\";\n\nexport function router() {\n  return express.Router();\n}\n";
    let case = |name: &str, lock: (&str, &str)| {
        let (dir, root) = named_repo(
            name,
            &[
                ("package.json", package),
                ("src/app.ts", source),
                ("src/routes.ts", other),
                lock,
            ],
        );
        run_settled(&root);
        let vault = root.join("obsidian");
        (
            dir,
            read(&vault, "05-Operations/Build and Test.md"),
            read(&vault, "03-Integrations/express.md"),
        )
    };
    let (_a, ops, express) = case(
        "classic",
        (
            "yarn.lock",
            "# yarn lockfile v1\n\n\nexpress@^4.18.0:\n  version \"4.19.2\"\n  resolved \"x\"\n",
        ),
    );
    assert!(
        ops.contains("yarn install --frozen-lockfile\nyarn run build\nyarn run test\n"),
        "{ops}"
    );
    assert!(
        express.contains("version `^4.18.0`, locked `4.19.2`"),
        "{express}"
    );
    let (_b, ops, express) = case(
        "berry",
        (
            "yarn.lock",
            "# This file is generated by running \"yarn install\" inside your project.\n\n__metadata:\n  version: 8\n\n\"express@npm:^4.18.0\":\n  version: 4.20.0\n  resolution: \"express@npm:4.20.0\"\n",
        ),
    );
    assert!(
        ops.contains("yarn install --immutable\nyarn run build\n"),
        "{ops}"
    );
    assert!(express.contains("locked `4.20.0`"), "{express}");
    let (_c, ops, express) = case(
        "bunny",
        (
            "bun.lock",
            "{\n  \"lockfileVersion\": 1,\n  \"workspaces\": { \"\": { \"name\": \"app\" } },\n  \"packages\": {\n    \"express\": [\"express@4.21.0\", \"\", {}, \"sha512-x\"],\n  }\n}\n",
        ),
    );
    assert!(
        ops.contains("bun install --frozen-lockfile\nbun run build\nbun run test\n"),
        "{ops}"
    );
    assert!(express.contains("locked `4.21.0`"), "{express}");
    // The binary lock file is not read, and bun says nothing about it.
    let (_d, ops, express) = case("binary", ("bun.lockb", "binary"));
    assert!(ops.contains("bun install\nbun run build\n"), "{ops}");
    assert!(!express.contains("locked"), "{express}");
}

/// A src-layout project with no `__init__.py` anywhere, and tests beside `src`.
fn namespace_project(files_extra: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let mut files = vec![
        (
            "pyproject.toml",
            "[project]\nname = \"shopkit\"\ndescription = \"Order handling.\"\ndependencies = [\"requests\"]\n\n[tool.pytest.ini_options]\ntestpaths = [\"tests\"]\n",
        ),
        (
            "src/shopkit/orders.py",
            "\"\"\"Orders and where they are kept.\"\"\"\nimport requests\n\n\nclass OrderBook:\n    \"\"\"Holds the orders of one customer.\"\"\"\n\n    def add(self, quantity):\n        return quantity\n\n\ndef load_orders(url):\n    return requests.get(url).json()\n\n\ndef count_orders(url):\n    return len(load_orders(url))\n",
        ),
        (
            "src/shopkit/services/billing.py",
            "\"\"\"Billing.\"\"\"\nimport requests\nfrom shopkit.orders import OrderBook\nimport shopkit.orders\n\n\ndef bill(book: OrderBook):\n    return shopkit.orders.load_orders(\"x\")\n\n\ndef refund(book: OrderBook):\n    return requests.post(\"x\")\n\n\ndef audit(book: OrderBook):\n    return shopkit.orders.count_orders(\"x\")\n",
        ),
        (
            "src/shopkit/__main__.py",
            "from shopkit.services.billing import bill\n\n\ndef main():\n    bill(None)\n\n\nmain()\n",
        ),
        (
            "tests/test_billing.py",
            "from shopkit.services.billing import bill\n\n\ndef test_bill():\n    assert bill\n",
        ),
    ];
    files.extend_from_slice(files_extra);
    named_repo("shopkit-repo", &files)
}

#[test]
fn a_python_src_layout_without_init_files_is_one_unit_whose_imports_resolve() {
    let (_dir, root) = namespace_project(&[]);
    run_settled(&root);
    let vault = root.join("obsidian");
    // One unit for the project, named by its build file, not one for each folder.
    assert_notes(
        &root,
        &[
            "01-Core/shopkit-repo/shopkit-repo.md",
            "03-Integrations/requests.md",
        ],
    );
    let units: Vec<String> = fs::read_dir(vault.join("01-Core"))
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    assert_eq!(units, ["shopkit-repo"], "{units:?}");
    let unit = read(&vault, "01-Core/shopkit-repo/shopkit-repo.md");
    assert!(
        unit.contains("- `pyproject.toml` — Python project manifest"),
        "{unit}"
    );
    // Only the real outside package is an integration.
    let requests = read(&vault, "03-Integrations/requests.md");
    assert!(
        requests.contains("imported by 2 source files"),
        "{requests}"
    );
    let billing = VaultMeta::load(&vault)
        .unwrap()
        .notes
        .values()
        .find(|e| e.path.ends_with("Billing Module.md"))
        .map(|e| read(&vault, &e.path))
        .expect("a note for the billing module");
    assert!(billing.contains("[[Orders Module]]"), "{billing}");
}

#[test]
fn an_explained_python_module_survives_the_change_of_its_module_path() {
    // Before: no build file, so the folders above `shop` are part of the name.
    let (_dir, root) = named_repo(
        "svcrepo",
        &[
            (
                "svc/src/shop/orders.py",
                "\"\"\"Orders and where they are kept.\"\"\"\n\n\ndef place(quantity):\n    return quantity\n\n\ndef cancel(quantity):\n    return -quantity\n\n\ndef total(quantities):\n    return sum(quantities)\n",
            ),
            (
                "svc/src/shop/billing.py",
                "from shop.orders import place\n\n\ndef bill():\n    return place(1)\n\n\ndef refund():\n    return place(2)\n\n\ndef audit():\n    return place(3)\n",
            ),
        ],
    );
    run_settled(&root);
    let note_of = |name: &str| -> String {
        VaultMeta::load(&root.join("obsidian"))
            .unwrap()
            .notes
            .values()
            .find(|e| e.path.ends_with(name))
            .unwrap_or_else(|| panic!("no note {name}"))
            .path
            .clone()
    };
    let old = note_of("Orders Module.md");
    assert!(old.contains("svc"), "{old}");
    explain(
        &root,
        &old,
        &[("How it works", "Orders are placed one line at a time.")],
        "",
    );

    // After: the build file makes `src` a root, and the module is `shop.orders`.
    write(
        &root,
        "svc/pyproject.toml",
        "[project]\nname = \"shop-svc\"\n",
    );
    let report = run(&root);
    let new = note_of("Orders Module.md");
    assert_ne!(old, new);
    assert!(
        report.moved.contains(&cw_wiki::Moved {
            from: old.clone(),
            to: new.clone()
        }),
        "{report:?}"
    );
    let vault = root.join("obsidian");
    assert!(!vault.join(&old).exists());
    let note = read(&vault, &new);
    assert!(
        note.contains("Orders are placed one line at a time."),
        "{note}"
    );
    let entry = entry_of(&root, &new);
    assert_eq!(entry.id, "mod:shop::orders");
    assert!(entry.explained.is_some());
    assert_eq!(report.link_rate, 1.0);
    // The next run changes nothing.
    let again = run(&root);
    assert!(
        again.written.is_empty() && again.moved.is_empty(),
        "{again:?}"
    );
}

/// A unit that changes its name or its folder while its notes keep their
/// ids (a `package.json` gets a `name`) must not strand them in a folder
/// whose map the run removes: the next run would fail on `[[_index]]`.
#[test]
fn notes_follow_their_unit_when_the_unit_changes_its_folder() {
    let module = |name: &str| {
        format!(
            "/** The {name}. */\nexport function {name}A(): number {{\n  return 1;\n}}\n\nexport function {name}B(): number {{\n  return 2;\n}}\n\nexport function {name}C(): number {{\n  return 3;\n}}\n"
        )
    };
    let (_dir, root) = named_repo(
        "renamed",
        &[
            (
                "web/package.json",
                "{ \"scripts\": { \"build\": \"tsc\" } }\n",
            ),
            ("web/src/cart.ts", &module("cart")),
            ("web/src/price.ts", &module("price")),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let old = "01-Core/web/Cart Module.md";
    assert_notes(&root, &[old]);
    explain(
        &root,
        old,
        &[("How it works", "The cart counts what a visitor picked.")],
        "",
    );

    write(
        &root,
        "web/package.json",
        "{ \"name\": \"storefront\", \"scripts\": { \"build\": \"tsc\" } }\n",
    );
    let report = run(&root);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
    let new = "01-Core/storefront/Cart Module.md";
    assert_notes(&root, &[new, "01-Core/storefront/Price Module.md"]);
    assert!(!vault.join(old).exists());
    assert!(!vault.join("01-Core/web").exists(), "{report:?}");
    // What an agent wrote goes along.
    let note = read(&vault, new);
    assert!(
        note.contains("The cart counts what a visitor picked."),
        "{note}"
    );
    assert!(entry_of(&root, new).explained.is_some());
    // And the next run is quiet.
    let again = run(&root);
    assert!(again.written.is_empty(), "{again:?}");
    assert_eq!(again.link_rate, 1.0);
}

/// A repository with a build file of every kind the operations note reads:
/// a Cargo workspace with a license policy, a Python project, a package.json
/// with scripts, a Go module, a .NET solution, CMake with tests, Maven and
/// Gradle.
fn every_build_file() -> (tempfile::TempDir, std::path::PathBuf) {
    named_repo(
        "polyglot",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("deny.toml", "[advisories]\n"),
            (
                ".github/workflows/ci.yml",
                "on: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test\n",
            ),
            (
                "crates/core/Cargo.toml",
                "[package]\nname = \"core\"\ndescription = \"Shared types\"\n",
            ),
            (
                "crates/core/src/lib.rs",
                "//! Shared types.\n\n/// Add two numbers.\npub fn add(a: u8, b: u8) -> u8 { a + b }\n",
            ),
            (
                "crates/app/Cargo.toml",
                "[package]\nname = \"app\"\n[dependencies]\ncore = { path = \"../core\" }\n",
            ),
            (
                "crates/app/src/main.rs",
                "//! The command line.\n\nfn main() {\n    println!(\"{}\", core::add(1, 2));\n}\n",
            ),
            ("py/requirements.txt", "requests>=2\n"),
            (
                "py/pyproject.toml",
                "[project]\nname = \"shop\"\ndependencies = [\"requests\"]\n",
            ),
            ("py/shop/__init__.py", "\"\"\"The shop.\"\"\"\n"),
            (
                "py/shop/__main__.py",
                "\"\"\"Runs the shop.\"\"\"\n\n\ndef main():\n    return 1\n\n\nif __name__ == \"__main__\":\n    main()\n",
            ),
            (
                "py/tests/test_shop.py",
                "from shop.__main__ import main\n\n\ndef test_main():\n    assert main()\n",
            ),
            (
                "web/package.json",
                "{ \"name\": \"web\", \"scripts\": { \"build\": \"tsc\", \"test\": \"jest\", \"lint\": \"eslint .\", \"start\": \"node dist\" } }\n",
            ),
            ("web/package-lock.json", "{ \"lockfileVersion\": 3 }\n"),
            (
                "web/src/index.ts",
                "/** Start the server. */\nexport function serve(): number {\n  return 1;\n}\n",
            ),
            ("svc/go.mod", "module example.com/svc\n\ngo 1.22\n"),
            (
                "svc/main.go",
                "package main\n\nimport \"example.com/svc/store\"\n\nfunc main() {\n\tstore.Open()\n}\n",
            ),
            (
                "svc/store/store.go",
                "// Package store keeps rows.\npackage store\n\n// Open opens the store.\nfunc Open() int { return 1 }\n",
            ),
            (
                "svc/store/store_test.go",
                "package store\n\nimport \"testing\"\n\nfunc TestOpen(t *testing.T) {\n\tif Open() != 1 {\n\t\tt.Fail()\n\t}\n}\n",
            ),
            (
                "dotnet/Shop.sln",
                "Microsoft Visual Studio Solution File, Format Version 12.00\n",
            ),
            (
                "dotnet/App/App.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n  </PropertyGroup>\n</Project>\n",
            ),
            (
                "dotnet/App/Program.cs",
                "namespace App;\n\n/// <summary>The entry point.</summary>\npublic static class Program\n{\n    public static void Main() { }\n}\n",
            ),
            (
                "dotnet/App.Tests/App.Tests.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <ItemGroup>\n    <PackageReference Include=\"xunit\" Version=\"2.9.0\" />\n  </ItemGroup>\n</Project>\n",
            ),
            (
                "dotnet/App.Tests/ProgramTests.cs",
                "using Xunit;\n\nnamespace App.Tests;\n\npublic class ProgramTests\n{\n    [Fact]\n    public void Runs() { App.Program.Main(); }\n}\n",
            ),
            (
                "CMakeLists.txt",
                "cmake_minimum_required(VERSION 3.20)\nproject(tool C)\nadd_executable(tool native/main.c)\nenable_testing()\nadd_executable(tool_test native/tests/tool_test.c)\nadd_test(NAME tool_test COMMAND tool_test)\n",
            ),
            (
                "native/main.c",
                "/* The tool. */\nint main(void) { return 0; }\n",
            ),
            ("native/tests/tool_test.c", "int main(void) { return 0; }\n"),
            (
                "java/pom.xml",
                "<project><groupId>com.acme</groupId><artifactId>billing</artifactId><version>1</version></project>\n",
            ),
            (
                "java/src/main/java/com/acme/Billing.java",
                "package com.acme;\n\n/** Bills customers. */\npublic class Billing {\n    public static void main(String[] args) { }\n}\n",
            ),
            (
                "kt/build.gradle.kts",
                "plugins { kotlin(\"jvm\") version \"2.0.0\" }\n",
            ),
            (
                "kt/src/main/kotlin/com/acme/report/Report.kt",
                "package com.acme.report\n\n/** Prints a report. */\nfun main() {\n    println(\"report\")\n}\n",
            ),
        ],
    )
}

/// The operations note prints the commands of every build file, in an order
/// and a wording other tools read: this pins its whole text.
#[test]
fn the_build_and_test_note_keeps_its_text() {
    let (_dir, root) = every_build_file();
    run(&root);
    let ops = read(&root.join("obsidian"), "05-Operations/Build and Test.md");
    assert_eq!(
        ops,
        "---\ntags: [operations]\n---\n\n# Build and Test\n\n> Commands and automation that build, check and test the repository.\n\n## Source\n\n- `.github/workflows/ci.yml` — CI workflow\n- `CMakeLists.txt` — CMake build\n- `Cargo.toml` — workspace manifest\n- `deny.toml` — license and advisory policy\n- `dotnet/App.Tests/App.Tests.csproj` — C# project\n- `dotnet/App/App.csproj` — C# project\n- `dotnet/Shop.sln` — solution\n- `java/pom.xml` — Maven build\n- `kt/build.gradle.kts` — Gradle build\n- `py/pyproject.toml` — Python project manifest\n- `py/requirements.txt` — Python dependencies\n- `svc/go.mod` — Go module\n- `web/package.json` — package manifest\n\n## How it works\n\nThe repository holds 1 Go module, 1 Python package, 2 crates, 1 C project, 2 C# projects, 1 Java module, 1 Kotlin module, and 1 TypeScript package. Run every command from the repository root.\n\n```sh\ncargo build --workspace\ncargo test --workspace\ncargo fmt --all\ncargo clippy --workspace --all-targets -- -D warnings\ncargo deny check\npython -m pip install -r py/requirements.txt\npython -m pip install -e py\npython -m shop\npython -m pytest\nnpm --prefix web ci\nnpm --prefix web run build\nnpm --prefix web run test\nnpm --prefix web run lint\nnpm --prefix web run start\nmvn -f java/pom.xml package\ngradle -p kt build\ndotnet build dotnet/Shop.sln\ndotnet test dotnet/Shop.sln\ndotnet run --project dotnet/App/App.csproj\ngo build -C svc ./...\ngo test -C svc ./...\ngo run -C svc .\ncmake -S . -B build\ncmake --build build\nctest --test-dir build\n```\n\nContinuous integration runs the same checks from `.github/workflows/ci.yml`.\n\n## Depends on\n\n- [[app]] — builds a binary\n- [[shop]] — runs from `__main__.py`\n- [[java]] — runs from `Billing.main`\n- [[kt]] — runs from `Report.kt`\n- [[App (app-csharp)]] — runs from `Program.Main`\n- [[svc]] — runs from `main.go`\n- [[tool]] — runs from `main.c`\n\n## See also\n\n- [[_index]]\n- [[Package Dependency Flow]]\n",
        "{ops}"
    );

    let (_dir, root) = named_repo(
        "workspace",
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("deny.toml", "[advisories]\n"),
            ("crates/core/Cargo.toml", "[package]\nname = \"core\"\n"),
            (
                "crates/core/src/lib.rs",
                "//! Shared types.\n\n/// Add two numbers.\npub fn add(a: u8, b: u8) -> u8 { a + b }\n",
            ),
            (
                "crates/app/Cargo.toml",
                "[package]\nname = \"app\"\n[dependencies]\ncore = { path = \"../core\" }\n",
            ),
            (
                "crates/app/src/main.rs",
                "//! The command line.\n\nfn main() {\n    println!(\"{}\", core::add(1, 2));\n}\n",
            ),
        ],
    );
    run(&root);
    let ops = read(&root.join("obsidian"), "05-Operations/Build and Test.md");
    assert_eq!(
        ops,
        "---\ntags: [operations]\n---\n\n# Build and Test\n\n> Commands and automation that build, check and test the repository.\n\n## Source\n\n- `Cargo.toml` — workspace manifest\n- `deny.toml` — license and advisory policy\n\n## How it works\n\nThe repository is a Cargo workspace of 2 packages. Run every command from the repository root.\n\n```sh\ncargo build --workspace\ncargo test --workspace\ncargo fmt --all\ncargo clippy --workspace --all-targets -- -D warnings\ncargo deny check\n```\n\n## Depends on\n\n- [[app]] — builds a binary\n\n## See also\n\n- [[_index]]\n- [[Crate Dependency Flow]]\n",
        "{ops}"
    );
}

/// The fixture with tests: inline tests in `book.rs`, two test files in the
/// engine's `tests/` folder and a file of 40 tests beside them, and a module
/// `ledger` nothing tests.
fn tested_fixture() -> tempfile::TempDir {
    let dir = fixture();
    let r = dir.path();
    write(
        r,
        "crates/engine/src/lib.rs",
        "//! Order matching engine.\npub mod book;\npub mod ledger;\npub mod pricing;\n",
    );
    write(
        r,
        "crates/engine/src/ledger.rs",
        "//! The ledger of trades.\n\n/// Record a trade.\npub fn record(ticks: u64) -> u64 { ticks }\n",
    );
    let book = read(r, "crates/engine/src/book.rs");
    write(
        r,
        "crates/engine/src/book.rs",
        &format!(
            "{book}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn starts_empty() {{}}\n}}\n"
        ),
    );
    write(
        r,
        "crates/engine/tests/book.rs",
        "use engine::book::OrderBook;\n\n#[test]\nfn inserts() {\n    let mut book = OrderBook::new();\n    book.insert(engine::pricing::Price(1));\n}\n\n#[test]\nfn best() {\n    let _ = OrderBook::new().best();\n}\n",
    );
    write(
        r,
        "crates/engine/tests/pricing.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn zero() {\n    let _ = Price::zero();\n}\n",
    );
    let many: String = (0..40)
        .map(|i| format!("#[test]\nfn zero_{i}() {{\n    let _ = Price::zero();\n}}\n\n"))
        .collect();
    write(
        r,
        "crates/engine/tests/big.rs",
        &format!("use engine::pricing::Price;\n\n{many}"),
    );
    dir
}

const SUITE: &str = "01-Core/engine/Tests of engine.md";
const BIG_SUITE: &str = "01-Core/engine/Tests of engine (big.rs).md";

#[test]
fn a_folder_of_tests_gets_a_suite_note_beside_its_unit() {
    let dir = tested_fixture();
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");

    let suite = read(&vault, SUITE);
    assert!(
        suite.starts_with(
            "---\ntags: [core, engine, test-suite]\n---\n\n# Tests of engine\n\n> Tests of the `engine` crate in `crates/engine/tests`: 2 files, 3 tests.\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains(
            "## Source\n\n- `crates/engine/tests/book.rs` — test file\n- `crates/engine/tests/pricing.rs` — test file\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains(
            "## Tests\n\n- `crates/engine/tests/book.rs` — 2 tests: `inserts`, `best`. Run: `cargo test -p engine --test book`.\n- `crates/engine/tests/pricing.rs` — 1 test: `zero`. Run: `cargo test -p engine --test pricing`.\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains(
            "## Protects\n\n- [[Book Module]]\n- [[OrderBook]]\n- [[Price]]\n- [[Pricing Module]]\n"
        ),
        "{suite}"
    );
    assert!(
        suite.contains("## See also\n\n- [[_index]]\n- [[engine]]\n- [[Testing]]\n"),
        "{suite}"
    );

    // The file of 40 tests stands alone, with every name listed.
    let big = read(&vault, BIG_SUITE);
    assert!(
        big.contains("> Tests of the `engine` crate in `crates/engine/tests/big.rs`: 40 tests.\n"),
        "{big}"
    );
    assert!(
        big.contains("- `crates/engine/tests/big.rs` — 40 tests: `zero_0`, `zero_1`,"),
        "{big}"
    );
    assert!(big.contains("`zero_39`. Run:"), "{big}");
    let entry = entry_of(dir.path(), SUITE);
    assert_eq!(entry.kind, cw_vault::NoteKind::Suite);
    assert_eq!(entry.id, "suite:dir:crates/engine/tests");
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        sources,
        [
            "crates/engine/tests/book.rs",
            "crates/engine/tests/pricing.rs"
        ]
    );
    // The map of the unit's folder lists them.
    let map = read(&vault, "01-Core/engine/_index.md");
    assert!(
        map.contains("- [[Tests of engine]] — tests of the `engine` crate"),
        "{map}"
    );
}

const BOOK_MODULE: &str = "01-Core/engine/Book Module.md";
const LEDGER: &str = "01-Core/engine/Ledger Module.md";

/// The body of the section `heading` of `note`.
fn section<'a>(note: &'a str, heading: &str) -> &'a str {
    let start = note
        .find(&format!("\n## {heading}\n\n"))
        .unwrap_or_else(|| panic!("no section {heading} in {note}"))
        + heading.len()
        + 6;
    let rest = &note[start..];
    rest[..rest.find("\n## ").unwrap_or(rest.len())].trim_end()
}

#[test]
fn a_code_note_lists_the_tests_that_reach_it() {
    let dir = tested_fixture();
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");

    let book = read(&vault, BOOK_MODULE);
    assert_eq!(
        section(&book, cw_vault::TESTED_BY_SECTION),
        "1 test inline in `crates/engine/src/book.rs`.\n\n- [[Tests of engine]] — `crates/engine/tests/book.rs`\n\n```sh\ncargo test -p engine --lib book::\ncargo test -p engine --test book\n```",
        "{book}"
    );
    // After what the module is, before the links.
    let at = |heading: &str| book.find(&format!("## {heading}\n")).unwrap();
    assert!(at("Items") < at("Tested by") && at("Tested by") < at("See also"));
    let ledger = read(&vault, LEDGER);
    assert_eq!(
        section(&ledger, cw_vault::TESTED_BY_SECTION),
        "No test reaches this code."
    );

    // The note of a crate links its suites and runs them all.
    let engine = read(&vault, "01-Core/engine/engine.md");
    assert_eq!(
        section(&engine, cw_vault::TESTED_BY_SECTION),
        "1 test inline in the crate's source files.\n\n- [[Tests of engine]]\n- [[Tests of engine (big.rs)]]\n\n```sh\ncargo test -p engine\n```",
        "{engine}"
    );
    let cli = read(&vault, "01-Core/cli/cli.md");
    assert_eq!(
        section(&cli, cw_vault::TESTED_BY_SECTION),
        "No test reaches this code."
    );

    // The listed test file is a source of the note; the manifest says which
    // notes name a test.
    let entry = entry_of(dir.path(), BOOK_MODULE);
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        sources,
        ["crates/engine/src/book.rs", "crates/engine/tests/book.rs"]
    );
    assert!(entry.tested);
    assert!(!entry_of(dir.path(), LEDGER).tested);
    assert!(entry_of(dir.path(), "01-Core/engine/engine.md").tested);
    assert!(!entry_of(dir.path(), "01-Core/cli/cli.md").tested);
    assert!(!entry_of(dir.path(), SUITE).tested);
}

const PROTECTS: &str = "The tests pin the zero price, which every empty book starts from.";

#[test]
fn what_the_tests_protect_goes_with_the_tests() {
    let dir = tested_fixture();
    run(dir.path());
    assert!(entry_of(dir.path(), PRICING_MODULE).tested);
    explain(
        dir.path(),
        PRICING_MODULE,
        &[
            ("How it works", PRICE_WORKS),
            (cw_vault::TESTS_SECTION, PROTECTS),
            ("Gotchas", PRICE_GOTCHA),
        ],
        "",
    );
    let vault = dir.path().join("obsidian");
    assert!(read(&vault, PRICING_MODULE).contains(PROTECTS));
    for test in ["book", "pricing", "big"] {
        fs::remove_file(dir.path().join(format!("crates/engine/tests/{test}.rs"))).unwrap();
    }

    let report = run(dir.path());
    let note = read(&vault, PRICING_MODULE);
    assert!(!note.contains(PROTECTS), "{note}");
    assert!(
        !note.contains(&format!("## {}", cw_vault::TESTS_SECTION)),
        "{note}"
    );
    assert!(
        note.contains(PRICE_WORKS) && note.contains(PRICE_GOTCHA),
        "{note}"
    );
    // Only the inline tests of `book.rs` still reach it, from a step away.
    assert_eq!(
        section(&note, cw_vault::TESTED_BY_SECTION),
        "No test file reaches this code within three steps."
    );
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(!entry.tested);
    assert_eq!(
        entry.explained.as_ref().unwrap().sections,
        ["How it works", "Gotchas"]
    );
    // The tests it described are gone: nothing for an agent to look at.
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert!(
        !report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
    assert!(
        report.merged.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
}

#[test]
fn a_change_to_a_listed_test_file_puts_the_explanation_behind() {
    let dir = tested_fixture();
    run(dir.path());
    explain(
        dir.path(),
        BOOK_MODULE,
        &[(cw_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    let vault = dir.path().join("obsidian");
    let before = read(&vault, BOOK_MODULE);
    let test = read(dir.path(), "crates/engine/tests/book.rs");
    write(
        dir.path(),
        "crates/engine/tests/book.rs",
        &format!("{test}\n#[test]\nfn empty() {{\n    let _ = OrderBook::new();\n}}\n"),
    );

    let report = run(dir.path());
    assert_eq!(report.behind, [BOOK_MODULE], "{report:?}");
    let entry = entry_of(dir.path(), BOOK_MODULE);
    assert_eq!(entry.behind, ["crates/engine/tests/book.rs changed"]);
    // The note names no count of the file's tests: it is not rewritten.
    assert_eq!(read(&vault, BOOK_MODULE), before);
    assert!(
        read(&vault, SUITE).contains("- `crates/engine/tests/book.rs` — 3 tests:"),
        "the suite note lists the new test"
    );
}

const BUILD_AND_TEST: &str = "05-Operations/Build and Test.md";
const EXTRA: &str = "01-Core/extra/extra.md";

#[test]
fn a_source_gone_from_an_untested_note_still_puts_its_explanation_behind() {
    // `deny.toml` is a source of the Build and Test note, which lists no test.
    let dir = tested_fixture();
    write(dir.path(), "deny.toml", "[advisories]\n");
    run(dir.path());
    let entry = entry_of(dir.path(), BUILD_AND_TEST);
    assert!(!entry.tested);
    assert!(entry.sources.iter().any(|s| s.path == "deny.toml"));
    explain(
        dir.path(),
        BUILD_AND_TEST,
        &[("How it works", "Run every command from the root.")],
        "",
    );
    fs::remove_file(dir.path().join("deny.toml")).unwrap();

    let report = run(dir.path());
    let entry = entry_of(dir.path(), BUILD_AND_TEST);
    assert_eq!(entry.behind, ["deny.toml is gone"], "{entry:?}");
    assert!(
        report.behind.iter().any(|p| p == BUILD_AND_TEST),
        "{report:?}"
    );
}

#[test]
fn a_source_file_gone_from_an_untested_crate_note_puts_its_explanation_behind() {
    let dir = tested_fixture();
    write(
        dir.path(),
        "crates/extra/Cargo.toml",
        "[package]\nname = \"extra\"\n",
    );
    write(
        dir.path(),
        "crates/extra/src/lib.rs",
        "pub fn helper() {}\n",
    );
    write(dir.path(), "crates/extra/src/main.rs", "fn main() {}\n");
    run(dir.path());
    let entry = entry_of(dir.path(), EXTRA);
    assert!(!entry.tested);
    assert!(
        entry
            .sources
            .iter()
            .any(|s| s.path == "crates/extra/src/lib.rs"),
        "{:?}",
        entry.sources
    );
    explain(
        dir.path(),
        EXTRA,
        &[("How it works", "The binary calls nothing.")],
        "",
    );
    fs::remove_file(dir.path().join("crates/extra/src/lib.rs")).unwrap();

    run(dir.path());
    let entry = entry_of(dir.path(), EXTRA);
    assert_eq!(
        entry.behind,
        ["crates/extra/src/lib.rs is gone"],
        "{entry:?}"
    );
}

#[test]
fn a_test_file_the_note_stops_listing_leaves_what_its_explanation_is_written_from() {
    let dir = tested_fixture();
    run(dir.path());
    explain(
        dir.path(),
        PRICING_MODULE,
        &[(cw_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    let listed = |root: &Path| -> Vec<String> {
        entry_of(root, PRICING_MODULE)
            .explained
            .unwrap()
            .sources
            .into_iter()
            .map(|s| s.path)
            .collect()
    };
    assert!(listed(dir.path()).contains(&"crates/engine/tests/big.rs".to_string()));

    // The file is gone; the note stays tested through the other two.
    fs::remove_file(dir.path().join("crates/engine/tests/big.rs")).unwrap();
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(entry.tested);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert!(!listed(dir.path()).contains(&"crates/engine/tests/big.rs".to_string()));

    // Its later edits are no reason either way: it is not listed again.
    write(
        dir.path(),
        "crates/engine/tests/big.rs",
        "fn unrelated() {}\n",
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);

    // A test file that is listed and changes still puts it behind.
    let test = read(dir.path(), "crates/engine/tests/pricing.rs");
    write(
        dir.path(),
        "crates/engine/tests/pricing.rs",
        &format!("{test}\n#[test]\nfn again() {{\n    let _ = Price::zero();\n}}\n"),
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert_eq!(entry.behind, ["crates/engine/tests/pricing.rs changed"]);
}

/// A test file of the engine that reaches `Price` directly.
fn add_more_tests(root: &Path) {
    write(
        root,
        "crates/engine/tests/more.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn more() {\n    let _ = Price::zero();\n}\n",
    );
}

/// The waiting reason of `note` in the agents' queue, if it waits.
fn why_of(root: &Path, note: &str) -> Option<cw_wiki::explanations::Why> {
    cw_wiki::explanations::every(root, &[])
        .unwrap()
        .notes
        .into_iter()
        .find(|n| n.path == note)
        .map(|n| n.why)
}

#[test]
fn a_test_file_that_becomes_listed_puts_a_written_tests_section_behind() {
    let dir = tested_fixture();
    let root = dir.path();
    run(root);
    explain(
        root,
        PRICING_MODULE,
        &[(cw_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    add_more_tests(root);
    let report = run(root);
    let vault = root.join("obsidian");
    let note = read(&vault, PRICING_MODULE);
    assert!(note.contains("crates/engine/tests/more.rs"), "{note}");
    // What the agent wrote of the tests may miss what the new file covers.
    let entry = entry_of(root, PRICING_MODULE);
    assert_eq!(
        entry.behind,
        ["crates/engine/tests/more.rs now tests this code"]
    );
    assert!(
        report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
    assert_eq!(
        why_of(root, PRICING_MODULE),
        Some(cw_wiki::explanations::Why::Behind)
    );

    // The agent writes the section again, from the files the note lists now.
    let brief = cw_wiki::explanations::brief(root, PRICING_MODULE).unwrap();
    let sent = cw_wiki::explanations::Submission {
        base: brief.base,
        sections: vec![cw_wiki::explanations::Written {
            heading: cw_vault::TESTS_SECTION.into(),
            text: PROTECTS.into(),
        }],
        ..Default::default()
    };
    let outcome = cw_wiki::explanations::submit(root, PRICING_MODULE, &sent).unwrap();
    assert!(
        matches!(outcome, cw_wiki::explanations::Outcome::Saved { .. }),
        "{outcome:?}"
    );
    let report = run(root);
    assert!(entry_of(root, PRICING_MODULE).behind.is_empty());
    assert!(
        !report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
}

#[test]
fn a_test_file_that_becomes_listed_leaves_an_explanation_without_the_tests_section_incomplete() {
    let dir = tested_fixture();
    let root = dir.path();
    run(root);
    explain(root, PRICING_MODULE, &[("How it works", PRICE_WORKS)], "");
    add_more_tests(root);
    let report = run(root);
    assert!(read(&root.join("obsidian"), PRICING_MODULE).contains("crates/engine/tests/more.rs"));
    // The explanation says nothing of the tests, so a new one is no reason
    // for it to be behind: the note waits, last, for that section.
    let entry = entry_of(root, PRICING_MODULE);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert!(
        !report.behind.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
    // It is the only explained note.
    assert_eq!(report.incomplete, 1, "{report:?}");
    assert_eq!(
        why_of(root, PRICING_MODULE),
        Some(cw_wiki::explanations::Why::Incomplete)
    );

    // The explanation was never written from the new file, so a later edit
    // of it is no reason either.
    write(
        root,
        "crates/engine/tests/more.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn other() {\n    let _ = Price::zero();\n}\n",
    );
    let report = run(root);
    let entry = entry_of(root, PRICING_MODULE);
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert_eq!(report.incomplete, 1, "{report:?}");
    assert_eq!(
        why_of(root, PRICING_MODULE),
        Some(cw_wiki::explanations::Why::Incomplete)
    );
}

#[test]
fn suite_notes_and_the_testing_note_wait_as_never_explained() {
    let dir = tested_fixture();
    let root = dir.path();
    run(root);
    for note in [SUITE, BIG_SUITE, TESTING] {
        assert!(root.join("obsidian").join(note).is_file(), "{note}");
        let entry = entry_of(root, note);
        assert!(entry.kind.explainable(), "{note}");
        assert_eq!(entry.explained, None, "{note}");
        assert_eq!(
            why_of(root, note),
            Some(cw_wiki::explanations::Why::Unexplained),
            "{note}"
        );
    }
}

/// The fixture with a chain of crates behind `engine`: `engine` uses
/// `util1`, which uses `util2`, and so on to `util4`. Only `engine` has tests.
fn chained_fixture() -> tempfile::TempDir {
    let dir = tested_fixture();
    let r = dir.path();
    let book = read(r, "crates/engine/src/book.rs");
    write(
        r,
        "crates/engine/src/book.rs",
        &format!("use util1::step;\n{book}\npub fn go() -> u64 {{ step() }}\n"),
    );
    write(
        r,
        "crates/engine/Cargo.toml",
        "[package]\nname = \"engine\"\ndescription = \"Order matching engine\"\n[dependencies]\nutil1 = { path = \"../util1\" }\n",
    );
    for n in 1..=4 {
        write(
            r,
            &format!("crates/util{n}/Cargo.toml"),
            &if n < 4 {
                format!(
                    "[package]\nname = \"util{n}\"\n[dependencies]\nutil{} = {{ path = \"../util{}\" }}\n",
                    n + 1,
                    n + 1
                )
            } else {
                format!("[package]\nname = \"util{n}\"\n")
            },
        );
        write(
            r,
            &format!("crates/util{n}/src/lib.rs"),
            &if n < 4 {
                format!(
                    "use util{}::step as next;\n\npub fn step() -> u64 {{ next() }}\n",
                    n + 1
                )
            } else {
                "pub fn step() -> u64 { 1 }\n".to_string()
            },
        );
    }
    let test = read(r, "crates/engine/tests/book.rs");
    write(
        r,
        "crates/engine/tests/book.rs",
        &format!("{test}\n#[test]\nfn goes() {{\n    let _ = engine::book::go();\n}}\n"),
    );
    dir
}

#[test]
fn a_crate_with_no_tests_of_its_own_says_how_near_the_tests_of_others_are() {
    let dir = chained_fixture();
    run(dir.path());
    let vault = dir.path().join("obsidian");
    let tested_by = |name: &str| {
        let note = read(&vault, &format!("01-Core/{name}/{name}.md"));
        section(&note, cw_vault::TESTED_BY_SECTION).to_string()
    };
    let near = "- [[Tests of engine]] — `crates/engine/tests/book.rs`\n\n```sh\ncargo test -p engine --test book\n```";
    // Within three steps: the tests are listed, and are sources of the note.
    for name in ["util1", "util2"] {
        assert_eq!(tested_by(name), near, "{name}");
        let entry = entry_of(dir.path(), &format!("01-Core/{name}/{name}.md"));
        assert!(entry.tested, "{name}");
        assert!(
            entry
                .sources
                .iter()
                .any(|s| s.path == "crates/engine/tests/book.rs"),
            "{name}: {:?}",
            entry.sources
        );
    }
    // Farther away the fixed sentence is the true one.
    for name in ["util3", "util4"] {
        assert_eq!(
            tested_by(name),
            "No test file reaches this code within three steps.",
            "{name}"
        );
        assert!(!entry_of(dir.path(), &format!("01-Core/{name}/{name}.md")).tested);
    }
    // Reached by no test at all.
    assert_eq!(tested_by("cli"), "No test reaches this code.");
}

#[test]
fn a_listed_file_of_examples_that_leaves_the_list_no_longer_makes_the_note_behind() {
    // The path rule of `units::is_test_file` knows no `examples` folder, the
    // test map does: only the recorded list tells what the note listed.
    let dir = tested_fixture();
    write(
        dir.path(),
        "crates/engine/examples/more.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn more() {\n    let _ = Price::zero();\n}\n",
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(
        entry
            .test_sources
            .contains(&"crates/engine/examples/more.rs".to_string()),
        "{:?}",
        entry.test_sources
    );
    explain(
        dir.path(),
        PRICING_MODULE,
        &[(cw_vault::TESTS_SECTION, PROTECTS)],
        "",
    );
    // It stops reaching the module, and is then edited.
    write(
        dir.path(),
        "crates/engine/examples/more.rs",
        "fn main() {}\n",
    );
    run(dir.path());
    let entry = entry_of(dir.path(), PRICING_MODULE);
    assert!(!entry.test_sources.iter().any(|p| p.contains("examples")));
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    write(
        dir.path(),
        "crates/engine/examples/more.rs",
        "fn main() { let _ = 1; }\n",
    );
    run(dir.path());
    assert!(entry_of(dir.path(), PRICING_MODULE).behind.is_empty());
    fs::remove_file(dir.path().join("crates/engine/examples/more.rs")).unwrap();
    run(dir.path());
    assert!(entry_of(dir.path(), PRICING_MODULE).behind.is_empty());
}

#[test]
fn an_own_source_in_a_folder_named_testing_stays_a_reason_for_behind() {
    // Its path looks like a test file's; the note never listed it as one.
    let dir = tested_fixture();
    let root = dir.path();
    write(
        root,
        "crates/engine/src/testing/mod.rs",
        "//! Helpers.\n\npub fn helper() -> u64 { 1 }\n",
    );
    let lib = read(root, "crates/engine/src/lib.rs");
    write(
        root,
        "crates/engine/src/lib.rs",
        &format!("{lib}pub mod testing;\n"),
    );
    write(
        root,
        "crates/engine/tests/helpers.rs",
        "#[test]\nfn helps() {\n    let _ = engine::testing::helper();\n}\n",
    );
    run(root);
    let note = "01-Core/engine/Testing Module.md";
    let entry = entry_of(root, note);
    assert!(entry.tested, "{entry:?}");
    assert!(
        !entry
            .test_sources
            .contains(&"crates/engine/src/testing/mod.rs".to_string())
    );
    explain(root, note, &[("How it works", "Helpers for tests.")], "");
    write(
        root,
        "crates/engine/src/testing/mod.rs",
        "//! Helpers.\n\npub fn helper() -> u64 { 2 }\n",
    );
    run(root);
    assert_eq!(
        entry_of(root, note).behind,
        ["crates/engine/src/testing/mod.rs changed"]
    );
}

const TESTING: &str = "05-Operations/Testing.md";

#[test]
fn the_testing_note_tells_how_to_run_the_tests_and_what_they_miss() {
    // A repository without tests has no such note.
    let plain = fixture();
    run(plain.path());
    assert!(!plain.path().join("obsidian").join(TESTING).exists());

    let dir = tested_fixture();
    write(
        dir.path(),
        "scripts/run-tests.ps1",
        "cargo test --workspace\n",
    );
    write(dir.path(), "scripts/build.ps1", "cargo build\n");
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let note = read(&vault, TESTING);
    assert!(
        note.starts_with("---\ntags: [operations]\n---\n\n# Testing\n\n> "),
        "{note}"
    );
    assert_eq!(
        section(&note, "Source"),
        "- `scripts/run-tests.ps1` — test script"
    );
    assert_eq!(
        section(&note, "How it works"),
        "```sh\ncargo test --workspace\n```\n\n```text\nFiles with tests: 4\nTests: 44\nSource files no test reaches: 2\ncrates/cli/src/main.rs\ncrates/engine/src/ledger.rs\n```"
    );
    assert_eq!(
        section(&note, "Depends on"),
        "- [[Tests of engine]] — 3 tests\n- [[Tests of engine (big.rs)]] — 40 tests"
    );
    assert!(
        note.contains("## See also\n\n- [[_index]]\n- [[Build and Test]]\n"),
        "{note}"
    );
    let entry = entry_of(dir.path(), TESTING);
    assert_eq!(entry.id, "ops:testing");
    assert_eq!(entry.kind, cw_vault::NoteKind::Operations);
    // The operations map and the home note name it.
    assert!(read(&vault, "05-Operations/_index.md").contains("[[Testing]]"));
    assert!(read(&vault, "_HOME.md").contains("Build and Test, Testing."));
}

/// The entry of the note with `id`.
fn entry_by_id(root: &Path, id: &str) -> cw_vault::NoteEntry {
    let meta = VaultMeta::load(&root.join("obsidian")).unwrap();
    meta.notes
        .get(id)
        .unwrap_or_else(|| panic!("no note {id} in {:?}", meta.notes.keys()))
        .clone()
}

#[test]
fn a_python_package_with_a_tests_folder_has_one_suite() {
    let (_dir, root) = named_repo(
        "shop",
        &[
            ("pyproject.toml", "[project]\nname = \"shop\"\n"),
            ("shop/__init__.py", ""),
            (
                "shop/cart.py",
                "\"\"\"The shopping cart.\"\"\"\n\n\nclass Cart:\n    \"\"\"Items a customer picked.\"\"\"\n\n    def add(self, item):\n        pass\n\n\ndef total(cart):\n    return 0\n\n\ndef empty():\n    return Cart()\n",
            ),
            (
                "tests/test_cart.py",
                "from shop.cart import Cart, total\n\n\ndef test_total():\n    assert total(Cart()) == 0\n\n\ndef test_add():\n    Cart().add(1)\n",
            ),
        ],
    );
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let suites: Vec<&str> = meta
        .notes
        .values()
        .filter(|e| e.kind == cw_vault::NoteKind::Suite)
        .map(|e| e.path.as_str())
        .collect();
    assert_eq!(suites, ["01-Core/shop/Tests of shop.md"]);
    assert_eq!(entry_by_id(&root, "suite:dir:tests").path, suites[0]);
    let suite = read(&vault, suites[0]);
    assert!(
        suite.contains("- `tests/test_cart.py` — 2 tests: `test_total`, `test_add`."),
        "{suite}"
    );

    let module = entry_by_id(&root, "mod:shop::cart");
    let note = read(&vault, &module.path);
    let tested = section(&note, cw_vault::TESTED_BY_SECTION);
    assert!(
        tested.starts_with("- [[Tests of shop]] — `tests/test_cart.py`\n\n```sh\n"),
        "{note}"
    );
    assert!(module.tested);
}

/// The `Tests` section of the only suite note of a Python package whose
/// `tests/` folder holds `count` test files.
fn tests_section_of_suite_with(count: usize) -> String {
    let cart = "\"\"\"The shopping cart.\"\"\"\n\n\ndef total(cart):\n    return 0\n";
    let owned: Vec<(String, String)> = (0..count)
        .map(|i| {
            (
                format!("tests/test_cart_{i:03}.py"),
                format!("from shop.cart import total\n\n\ndef test_total_{i}():\n    assert total(None) == 0\n"),
            )
        })
        .collect();
    let mut files: Vec<(&str, &str)> = vec![
        ("pyproject.toml", "[project]\nname = \"shop\"\n"),
        ("shop/__init__.py", ""),
        ("shop/cart.py", cart),
    ];
    files.extend(owned.iter().map(|(p, t)| (p.as_str(), t.as_str())));
    let (_dir, root) = named_repo("shop", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let suite = read(&vault, "01-Core/shop/Tests of shop.md");
    assert!(
        suite.contains(&format!(": {count} files, {count} tests.\n")),
        "{suite}"
    );
    section(&suite, "Tests").to_string()
}

#[test]
fn a_suite_note_lists_at_most_the_listed_file_cap_of_files() {
    let cap = 40;
    let tests = tests_section_of_suite_with(cap + 2);
    let lines: Vec<&str> = tests.lines().collect();
    assert_eq!(lines.len(), cap + 1, "{tests}");
    assert!(lines[..cap].iter().all(|l| l.starts_with("- `tests/")));
    assert_eq!(lines[cap], "- and 2 more");
}

#[test]
fn a_suite_note_at_the_listed_file_cap_has_no_more_line() {
    let tests = tests_section_of_suite_with(40);
    assert_eq!(tests.lines().count(), 40, "{tests}");
    assert!(!tests.contains("more"), "{tests}");
}

fn go_service(extra: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf) {
    let mut files = vec![
        ("go.mod", "module example.com/svc\n\ngo 1.22\n"),
        (
            "store.go",
            "package svc\n\n// Store keeps values.\ntype Store struct{ values map[string]string }\n\n// Put keeps a value.\nfunc (s *Store) Put(k, v string) { s.values[k] = v }\n\n// Get reads a value.\nfunc (s *Store) Get(k string) string { return s.values[k] }\n\n// New makes a store.\nfunc New() *Store { return &Store{values: map[string]string{}} }\n",
        ),
        (
            "store_test.go",
            "package svc\n\nimport \"testing\"\n\nfunc TestPut(t *testing.T) {\n\tNew().Put(\"a\", \"b\")\n}\n\nfunc TestGet(t *testing.T) {\n\t_ = New().Get(\"a\")\n}\n",
        ),
    ];
    files.extend_from_slice(extra);
    named_repo("svc", &files)
}

/// The title of the note of the only unit of a repository.
fn unit_title(root: &Path) -> String {
    let meta = VaultMeta::load(&root.join("obsidian")).unwrap();
    let unit = meta
        .notes
        .values()
        .find(|e| e.id.starts_with("crate:"))
        .unwrap();
    let file = unit.path.rsplit('/').next().unwrap();
    file.trim_end_matches(".md").to_string()
}

#[test]
fn go_tests_beside_the_code_get_a_suite_note() {
    let (_dir, root) = go_service(&[]);
    run_settled(&root);
    let unit = unit_title(&root);
    let loose = entry_by_id(&root, "suite:loose:");
    assert!(
        loose.path.ends_with(&format!("/Tests of {unit}.md")),
        "{}",
        loose.path
    );

    // Beside a folder of tests, the tests beside the code say where they are.
    let (_dir, root) = go_service(&[(
        "e2e/flow_test.go",
        "package e2e\n\nimport (\n\t\"testing\"\n\n\t\"example.com/svc\"\n)\n\nfunc TestFlow(t *testing.T) {\n\tsvc.New().Put(\"a\", \"b\")\n}\n",
    )]);
    run_settled(&root);
    let unit = unit_title(&root);
    let loose = entry_by_id(&root, "suite:loose:");
    assert!(
        loose
            .path
            .ends_with(&format!("/Tests of {unit} (beside the code).md")),
        "{}",
        loose.path
    );
    let folder = entry_by_id(&root, "suite:dir:e2e");
    assert!(
        folder.path.ends_with(&format!("/Tests of {unit}.md")),
        "{}",
        folder.path
    );
}

/// Every note of the vault at `root`, by path.
fn notes_of(root: &Path) -> std::collections::BTreeMap<String, String> {
    let vault = root.join("obsidian");
    VaultMeta::load(&vault)
        .unwrap()
        .notes
        .values()
        .map(|e| (e.path.clone(), read(&vault, &e.path)))
        .collect()
}

/// Copy the files of `from` into `to`, with every line end `ending`.
fn copy_with_line_ends(from: &Path, to: &Path, ending: &str) {
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_with_line_ends(&path, &target, ending);
        } else {
            let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            fs::create_dir_all(to).unwrap();
            fs::write(&target, text.replace('\n', ending)).unwrap();
        }
    }
}

#[test]
fn line_ends_change_no_test_fact() {
    let source = tested_fixture();
    let notes: Vec<_> = ["\n", "\r\n"]
        .iter()
        .map(|ending| {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("repo");
            copy_with_line_ends(source.path(), &root, ending);
            run(&root);
            (dir, notes_of(&root))
        })
        .collect();
    assert!(notes[0].1.contains_key(SUITE));
    assert_eq!(notes[0].1, notes[1].1);
}

#[test]
fn a_second_sync_of_a_tested_repository_writes_nothing() {
    let dir = tested_fixture();
    let first = run(dir.path());
    let before = notes_of(dir.path());
    let second = run(dir.path());
    assert!(
        second.written.is_empty()
            && second.merged.is_empty()
            && second.proposed.is_empty()
            && second.behind.is_empty(),
        "{second:?}"
    );
    assert_eq!(second.kept, first.written.len());
    assert_eq!(notes_of(dir.path()), before);
    assert!(
        proposal::list(&dir.path().join("obsidian"))
            .unwrap()
            .is_empty()
    );
    // The rendering of test facts refreshed every note once.
    assert_eq!(cw_wiki::TEMPLATE_VERSION, 3);
    let meta = VaultMeta::load(&dir.path().join("obsidian")).unwrap();
    assert_eq!(meta.manifest.template_version, 3);
}

const CI_WORKFLOW: &str = "05-Operations/CI Workflow (ci.yml).md";
const RELEASE_WORKFLOW: &str = "05-Operations/CI Workflow (release.yml).md";
const PUSH_TO_RELEASE: &str = "05-Operations/From Push to Release.md";
const CI_FILE: &str = ".github/workflows/ci.yml";
const SETUP_ACTION: &str = ".github/actions/setup/action.yml";

const CI_TEXT: &str = "name: CI\non:\n  push:\n    branches: [main, 'release/*']\n  pull_request:\n  schedule:\n    - cron: '0 3 * * 1'\njobs:\n  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v4\n      - uses: ./.github/actions/setup\n      - run: cargo fmt --all -- --check\n      - run: cargo clippy -p engine\n  test:\n    name: Test the engine\n    needs: [lint]\n    runs-on: ${{ matrix.os }}\n    strategy:\n      matrix:\n        os: [ubuntu-latest, windows-latest]\n    env:\n      RUST_LOG: debug\n    steps:\n      - name: Run the tests\n        run: |\n          cargo test -p engine\n          pwsh scripts/check.ps1\n  release:\n    needs: [lint, test]\n    uses: ./.github/workflows/release.yml\n    secrets: inherit\n";
const RELEASE_TEXT: &str = "name: Release\non:\n  workflow_call:\n  push:\n    tags: ['v*']\njobs:\n  publish:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo build --release\n";

/// The fixture with tests, two workflows, a local action and a script.
fn ci_fixture() -> tempfile::TempDir {
    let dir = tested_fixture();
    let r = dir.path();
    write(r, CI_FILE, CI_TEXT);
    write(r, ".github/workflows/release.yml", RELEASE_TEXT);
    write(
        r,
        SETUP_ACTION,
        "name: setup\nruns:\n  using: composite\n  steps: []\n",
    );
    write(r, "scripts/check.ps1", "Write-Host check\n");
    dir
}

#[test]
fn a_workflow_file_gets_a_note_with_its_triggers_jobs_and_links() {
    let dir = ci_fixture();
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    assert_eq!(
        read(&vault, CI_WORKFLOW),
        "---\ntags: [operations, ci-workflow]\n---\n\n# CI Workflow (ci.yml)\n\n> GitHub Actions workflow in `.github/workflows/ci.yml`, named `CI`: 3 jobs, started by `push`, `pull_request`, and `schedule`.\n\n## Source\n\n- `.github/workflows/ci.yml` — workflow file\n- `.github/actions/setup/action.yml` — local action\n\n## Triggers\n\n- `push` — branches: `main`, `release/*`.\n- `pull_request`\n- `schedule` — cron: `0 3 * * 1`.\n\n## Jobs\n\n```mermaid\nflowchart LR\n    n0[\"lint\"]\n    n1[\"test\"]\n    n2[\"release\"]\n    n0 --> n1\n    n0 --> n2\n    n1 --> n2\n```\n\n- `lint`: Runs on `ubuntu-latest`. Step labels: format and lint. Points at [[engine]].\n  - `actions/checkout@v4`\n  - `./.github/actions/setup`\n  - `cargo fmt --all -- --check` — format\n  - `cargo clippy -p engine` — lint\n- `test` (`Test the engine`): Runs on `${{ matrix.os }}`. Needs `lint`. Matrix: `os` = `ubuntu-latest, windows-latest`. Step labels: test. Points at [[engine]] and `scripts/check.ps1`. Environment variables: `RUST_LOG`.\n  - `Run the tests` — test\n- `release`: Needs `lint` and `test`. Calls [[CI Workflow (release.yml)]]. Passes on all its secrets.\n\n## See also\n\n- [[_index]]\n- [[From Push to Release]]\n- [[Testing]]\n- [[Build and Test]]\n"
    );
    // No job needs another: the list stands alone.
    assert_eq!(
        read(&vault, RELEASE_WORKFLOW),
        "---\ntags: [operations, ci-workflow]\n---\n\n# CI Workflow (release.yml)\n\n> GitHub Actions workflow in `.github/workflows/release.yml`, named `Release`: 1 job, started by `workflow_call` and `push`.\n\n## Source\n\n- `.github/workflows/release.yml` — workflow file\n\n## Triggers\n\n- `workflow_call`\n- `push` — tags: `v*`.\n\n## Jobs\n\n- `publish`: Runs on `ubuntu-latest`. Step labels: build.\n  - `cargo build --release` — build\n\n## See also\n\n- [[_index]]\n- [[From Push to Release]]\n- [[Build and Test]]\n"
    );
    let entry = entry_of(dir.path(), CI_WORKFLOW);
    assert_eq!(entry.kind, cw_vault::NoteKind::Workflow);
    assert_eq!(entry.id, "workflow:.github/workflows/ci.yml");
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(sources, [CI_FILE, SETUP_ACTION]);
    // The map of the folder lists them.
    let map = read(&vault, "05-Operations/_index.md");
    assert!(map.contains("[[CI Workflow (ci.yml)]]"), "{map}");
    assert!(map.contains("[[From Push to Release]]"), "{map}");
}

#[test]
fn a_workflow_file_that_does_not_parse_still_gets_its_note() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/broken.yml", "jobs: [oops\n");
    write(dir.path(), ".github/workflows/empty.yml", "");
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let broken = read(&vault, "05-Operations/CI Workflow (broken.yml).md");
    assert!(
        broken.contains(
            "> GitHub Actions workflow in `.github/workflows/broken.yml`, which CodeWiki could not read.\n\n## Source\n\n- `.github/workflows/broken.yml` — workflow file\n\n## Jobs\n\nCodeWiki could not read this file: line 1, column "
        ),
        "{broken}"
    );
    assert!(!broken.contains("## Triggers"), "{broken}");
    assert!(!broken.contains("oops"), "{broken}");
    let empty = read(&vault, "05-Operations/CI Workflow (empty.yml).md");
    assert!(
        empty.contains("## Jobs\n\nCodeWiki could not read this file: The file is empty.\n"),
        "{empty}"
    );
    // The others are rendered as before.
    assert!(read(&vault, CI_WORKFLOW).contains("## Triggers\n\n- `push` — branches:"));
}

const HOSTILE: &str = "name: '[[x]]'\non:\n  push:\n    branches: ['![[y]]', '# Heading', 'a`b', 'x|y', 'q\"]', '-->', 'src/main.rs:12', '', '日本語']\njobs:\n  '[[x]]':\n    name: '# Heading'\n    runs-on: \"a\\tb\"\n    steps:\n      - name: '![[y]]'\n        run: echo x\n      - name: \"a `b` | c \\\"q\\\"] --> d\"\n        run: |\n          cargo test src/main.rs:12 && ./run`x`.sh\n          echo \"# not a heading\"\n      - name: \"line one\\nline two\"\n        run: cargo build\n      - name: 'src/main.rs:12'\n      - name: ''\n      - uses: 'x/y@v1 [[z]]'\n      - run: \"```\\n## Heading\\n[[w]]\"\n      - run: \"## Heading [[w]] #tag\"\n      - run: 'cargo test --manifest-path src/main.rs:12'\n  '```':\n    needs: ['[[x]]', ghost, '```']\n    steps:\n      - name: '```mermaid'\n        run: cargo test\n  '\"]-->':\n    runs-on: 'x\"] --> y[\"'\n    needs: ['```']\n";

#[test]
fn nothing_a_workflow_file_says_can_fail_the_lint() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/hostile.yml", HOSTILE);
    write(dir.path(), ".github/workflows/a [b] #c.yml", HOSTILE);
    // A backtick, comment marks, math marks and a direction override in a
    // file name, a file name of 120 characters, and a job that calls the
    // first of them.
    let odd_name = "odd `x` %%c%% $m$ \u{202e}d.yml";
    write(
        dir.path(),
        &format!(".github/workflows/{odd_name}"),
        HOSTILE,
    );
    let long_name = format!("{}.yml", "l".repeat(120));
    write(
        dir.path(),
        &format!(".github/workflows/{long_name}"),
        HOSTILE,
    );
    write(
        dir.path(),
        ".github/workflows/caller.yml",
        &format!("on: push\njobs:\n  call:\n    uses: ./.github/workflows/{odd_name}\n"),
    );
    // File names of 80 CJK characters, and of 70 of them and 30 ASCII ones,
    // are 244 bytes long; the note's file name must fit 255 bytes too.
    let cjk_name = format!("{}.yml", "日".repeat(80));
    write(
        dir.path(),
        &format!(".github/workflows/{cjk_name}"),
        RELEASE_TEXT,
    );
    let mixed_name = format!("{}{}.yml", "語".repeat(70), "m".repeat(30));
    write(
        dir.path(),
        &format!(".github/workflows/{mixed_name}"),
        RELEASE_TEXT,
    );
    // `run_settled` lints each written note in strict mode and runs a second
    // sync that must write nothing.
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let weird = read(&vault, "05-Operations/CI Workflow (odd 'x' c m d.yml).md");
    assert!(
        weird.contains("- `.github/workflows/odd 'x' %%c%% $m$ d.yml` — workflow file"),
        "{weird}"
    );
    assert!(
        weird.starts_with(
            "---\ntags: [operations, ci-workflow]\n---\n\n# CI Workflow (odd 'x' c m d.yml)\n"
        ),
        "{weird}"
    );
    let caller = read(&vault, "05-Operations/CI Workflow (caller.yml).md");
    assert!(
        caller.contains("Calls [[CI Workflow (odd 'x' c m d.yml)]]."),
        "{caller}"
    );
    assert!(
        read(&vault, PUSH_TO_RELEASE).contains("[[CI Workflow (odd 'x' c m d.yml)]] — started by"),
    );
    let long_title = format!("CI Workflow ({}…)", "l".repeat(100));
    assert!(
        read(&vault, &format!("05-Operations/{long_title}.md")).contains("`.github/workflows/llll"),
    );
    let hostile = read(&vault, "05-Operations/CI Workflow (hostile.yml).md");
    assert!(hostile.contains("`[[x]]`"), "{hostile}");
    assert!(hostile.contains("`![[y]]`"), "{hostile}");
    assert!(hostile.contains("`# Heading`"), "{hostile}");
    assert!(hostile.contains("`src/main.rs:12 `"), "{hostile}");
    assert!(hostile.contains("`line one line two`"), "{hostile}");
    assert!(hostile.contains("`(empty)`"), "{hostile}");
    assert!(hostile.contains("`a'b`"), "{hostile}");
    // The diagram keeps one line for each node.
    let diagram = &hostile[hostile.find("```mermaid").unwrap()..];
    let diagram = &diagram[..diagram[3..].find("```").unwrap() + 6];
    assert!(
        diagram.contains("n1[\"job 2\"]") && diagram.contains("n0 --> n1"),
        "{diagram}"
    );
    for line in diagram.lines().skip(2).take_while(|l| *l != "```") {
        assert!(line.starts_with("    n"), "{line:?}");
    }
    // A file name no vault accepts is made fit, and the note is linked.
    let odd = read(&vault, "05-Operations/CI Workflow (a b c.yml).md");
    assert!(odd.contains("- `.github/workflows/a [b] #c.yml` — workflow file"));
    assert!(read(&vault, PUSH_TO_RELEASE).contains("[[CI Workflow (a b c.yml)]]"));
    let mut cjk_notes = 0;
    for entry in std::fs::read_dir(vault.join("05-Operations")).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(name.len() <= 255, "{} bytes: {name}", name.len());
        if name.starts_with("CI Workflow (日") || name.starts_with("CI Workflow (語") {
            cjk_notes += 1;
        }
    }
    assert_eq!(cjk_notes, 2);
    let again = run(dir.path());
    assert!(again.written.is_empty(), "{:?}", again.written);
}

#[test]
fn a_workflow_file_with_thousands_of_names_gets_a_short_note() {
    let dir = ci_fixture();
    let mut text = String::from("on:\n");
    for i in 0..5_000 {
        text.push_str(&format!("  ev{i}:\n"));
    }
    text.push_str("jobs:\n  big:\n    runs-on: ubuntu-latest\n    steps:\n      - run: |\n");
    let mut secrets = String::new();
    for i in 0..5_000 {
        secrets.push_str(&format!(" ${{{{ secrets.S{i} }}}}"));
    }
    text.push_str(&format!("          echo{secrets}\n"));
    text.push_str("      - run: |\n");
    for i in 0..5_000 {
        write(dir.path(), &format!("scripts/t{i}.sh"), "echo hi\n");
        text.push_str(&format!("          bash scripts/t{i}.sh\n"));
    }
    write(dir.path(), ".github/workflows/big.yml", &text);
    let started = std::time::Instant::now();
    run_settled(dir.path());
    assert!(started.elapsed() < std::time::Duration::from_secs(120));
    let big = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (big.yml).md",
    );
    let more = ", and 4980 more";
    let summary = big.lines().find(|l| l.starts_with("> ")).unwrap();
    assert!(summary.contains(&format!("`ev19`{more}.")), "{summary}");
    assert!(summary.len() < 600, "{} bytes", summary.len());
    let triggers = &big[big.find("## Triggers").unwrap()..big.find("## Jobs").unwrap()];
    assert_eq!(triggers.matches("\n- `ev").count(), 20, "{triggers}");
    assert!(triggers.contains("\n- and 4980 more\n"), "{triggers}");
    let job = big.lines().find(|l| l.starts_with("- `big`")).unwrap();
    assert!(job.contains(&format!("`S19`{more}.")), "{job}");
    // The 5,000 scripts share the note of their folder: one link.
    assert!(
        job.contains("Points at [[Scripts Folder]]. Secrets:"),
        "{job}"
    );
    assert!(job.len() < 3_000, "{} bytes", job.len());
}

#[test]
fn a_script_with_a_note_of_its_own_links_to_that_note() {
    let dir = ci_fixture();
    write(
        dir.path(),
        ".github/workflows/py.yml",
        "on: push\njobs:\n  tool:\n    steps:\n      - run: wc -l crates/engine/src/book.rs\n      - run: pwsh scripts/check.ps1\n",
    );
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let own = meta
        .notes
        .values()
        .find(|e| {
            e.sources
                .iter()
                .any(|s| s.path == "crates/engine/src/book.rs")
                && e.id.starts_with("mod:")
        })
        .expect("a note of the script");
    let stem = own.path.trim_end_matches(".md").rsplit('/').next().unwrap();
    let note = read(&vault, "05-Operations/CI Workflow (py.yml).md");
    let job = note.lines().find(|l| l.starts_with("- `tool`")).unwrap();
    assert!(job.contains(&format!("[[{stem}]]")), "{job}");
}

#[test]
fn the_guide_draws_at_most_thirty_nodes_and_counts_the_rest() {
    let dir = ci_fixture();
    for i in 0..40 {
        write(
            dir.path(),
            &format!(".github/workflows/w{i}.yml"),
            &format!("on: e{i}\njobs:\n  a:\n    runs-on: x\n"),
        );
    }
    for i in 0..25 {
        write(
            dir.path(),
            &format!(".github/actions/u{i:02}/action.yml"),
            "name: spare\nruns:\n  using: composite\n  steps: []\n",
        );
    }
    run_settled(dir.path());
    let guide = read(&dir.path().join("obsidian"), PUSH_TO_RELEASE);
    assert!(
        guide.contains(
            "— local action no workflow uses\n- and 5 more local actions no workflow uses\n- `.github/workflows/"
        ),
        "{guide}"
    );
    assert_eq!(guide.matches("— local action no workflow uses").count(), 20);
    let diagram = &guide[guide.find("```mermaid").unwrap()..];
    let diagram = &diagram[..diagram[3..].find("```").unwrap() + 6];
    let nodes = diagram.lines().filter(|l| l.contains("[\"")).count();
    // The 14 workflows drawn start 16 events; `pull_request` and `schedule`
    // start the same workflow (ci.yml) and share a node, so 15 event nodes
    // and 14 workflow nodes make 29.
    assert_eq!(nodes, 29, "{diagram}");
    // 44 events and 42 workflows exist; a workflow is drawn with its events.
    assert!(
        guide.contains("```\n\nThe diagram leaves out 28 events and 28 workflows.\n"),
        "{guide}"
    );
    assert!(diagram.contains(" --> w13\n"), "{diagram}");
    assert!(!diagram.contains("    w14["), "{diagram}");
}

/// The diagram of the guide of the repository under `root`.
fn guide_diagram(root: &Path) -> String {
    let guide = read(&root.join("obsidian"), PUSH_TO_RELEASE);
    let diagram = &guide[guide.find("```mermaid").unwrap()..];
    diagram[..diagram[3..].find("```").unwrap() + 6].to_string()
}

#[test]
fn events_that_start_the_same_workflows_are_one_node_of_the_guide() {
    let dir = tested_fixture();
    for name in ["a", "b", "c", "d", "e"] {
        write(
            dir.path(),
            &format!(".github/workflows/{name}.yml"),
            "on: [push, pull_request]\njobs:\n  x:\n    runs-on: x\n",
        );
    }
    run_settled(dir.path());
    // Two events and five workflows: one node for the events, five arrows.
    assert_eq!(
        guide_diagram(dir.path()),
        "```mermaid\nflowchart LR\n    e0[\"push, pull_request\"]\n    w0[\"a.yml\"]\n    w1[\"b.yml\"]\n    w2[\"c.yml\"]\n    w3[\"d.yml\"]\n    w4[\"e.yml\"]\n    e0 --> w0\n    e0 --> w1\n    e0 --> w2\n    e0 --> w3\n    e0 --> w4\n```"
    );
}

#[test]
fn events_with_different_sets_stay_nodes_of_their_own_in_the_guide() {
    let dir = tested_fixture();
    for (name, event) in [("a", "push"), ("b", "pull_request"), ("c", "schedule")] {
        write(
            dir.path(),
            &format!(".github/workflows/{name}.yml"),
            &format!("on: {event}\njobs:\n  x:\n    runs-on: x\n"),
        );
    }
    run_settled(dir.path());
    // No two events share their workflows: one node for each, as before.
    assert_eq!(
        guide_diagram(dir.path()),
        "```mermaid\nflowchart LR\n    e0[\"push\"]\n    e1[\"pull_request\"]\n    e2[\"schedule\"]\n    w0[\"a.yml\"]\n    w1[\"b.yml\"]\n    w2[\"c.yml\"]\n    e0 --> w0\n    e1 --> w1\n    e2 --> w2\n```"
    );
}

#[test]
fn two_workflow_files_with_one_cleaned_title_get_two_notes() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/a%b.yml", RELEASE_TEXT);
    write(dir.path(), ".github/workflows/a$b.yml", RELEASE_TEXT);
    run_settled(dir.path());
    let meta = VaultMeta::load(&dir.path().join("obsidian")).unwrap();
    let paths: Vec<&str> = meta
        .notes
        .values()
        .filter(|e| e.id.starts_with("workflow:.github/workflows/a"))
        .map(|e| e.path.as_str())
        .collect();
    assert_eq!(paths.len(), 2, "{paths:?}");
    assert_ne!(paths[0], paths[1]);
    let guide = read(&dir.path().join("obsidian"), PUSH_TO_RELEASE);
    for path in &paths {
        let stem = path.rsplit('/').next().unwrap().trim_end_matches(".md");
        assert!(guide.contains(&format!("[[{stem}]]")), "{stem}: {guide}");
    }
}

#[test]
fn a_local_action_a_workflow_uses_is_a_source_of_its_note() {
    let dir = ci_fixture();
    run(dir.path());
    explain(
        dir.path(),
        CI_WORKFLOW,
        &[("What it checks", "It formats, lints and tests the engine.")],
        "",
    );
    write(
        dir.path(),
        SETUP_ACTION,
        "name: setup the toolchain\nruns:\n  using: composite\n  steps: []\n",
    );
    let report = run(dir.path());
    assert_eq!(report.behind, [CI_WORKFLOW], "{report:?}");
    let entry = entry_of(dir.path(), CI_WORKFLOW);
    assert_eq!(
        entry.behind,
        [format!("{SETUP_ACTION} changed")],
        "{entry:?}"
    );
    assert!(
        read(&dir.path().join("obsidian"), CI_WORKFLOW)
            .contains("It formats, lints and tests the engine.")
    );
}

#[test]
fn the_guide_cites_dependabot_and_the_actions_no_workflow_uses() {
    let dir = ci_fixture();
    write(
        dir.path(),
        ".github/dependabot.yml",
        "version: 2\nupdates: []\n",
    );
    write(
        dir.path(),
        ".github/actions/spare/action.yaml",
        "name: spare\nruns:\n  using: composite\n  steps: []\n",
    );
    run_settled(dir.path());
    let vault = dir.path().join("obsidian");
    let guide = read(&vault, PUSH_TO_RELEASE);
    assert!(
        guide.contains(
            "## Source\n\n- `.github/dependabot.yml` — Dependabot configuration\n- `.github/actions/spare/action.yaml` — local action no workflow uses\n- `.github/workflows/ci.yml` — workflow file\n- `.github/workflows/release.yml` — workflow file\n"
        ),
        "{guide}"
    );
    assert!(
        guide.contains(
            "```mermaid\nflowchart LR\n    e0[\"push\"]\n    e1[\"pull_request, schedule\"]\n    e2[\"workflow_call\"]\n    w0[\"ci.yml\"]\n    w1[\"release.yml\"]\n    e0 --> w0\n    e1 --> w0\n    e2 --> w1\n    e0 --> w1\n    w0 --> w1\n```\n"
        ),
        "{guide}"
    );
    assert!(
        guide.contains(
            "## Depends on\n\n- [[CI Workflow (ci.yml)]] — started by `push`, `pull_request`, and `schedule`\n- [[CI Workflow (release.yml)]] — started by `workflow_call` and `push`\n\n## See also\n\n- [[_index]]\n- [[Build and Test]]\n- [[Testing]]\n"
        ),
        "{guide}"
    );
    let entry = entry_of(dir.path(), PUSH_TO_RELEASE);
    assert_eq!(entry.kind, cw_vault::NoteKind::Operations);
    assert_eq!(entry.id, "ops:push-to-release");
    // The note about the workflow that uses the setup action cites it.
    assert!(
        !entry.sources.iter().any(|s| s.path == SETUP_ACTION),
        "{entry:?}"
    );

    explain(
        dir.path(),
        PUSH_TO_RELEASE,
        &[(
            "How it works",
            "A push starts the checks; a version tag starts the release.",
        )],
        "",
    );
    let woven = read(&vault, PUSH_TO_RELEASE);
    assert!(woven.contains("e0 --> w0"), "the diagram stays: {woven}");
    write(
        dir.path(),
        ".github/dependabot.yml",
        "version: 2\nupdates:\n  - package-ecosystem: cargo\n",
    );
    let report = run(dir.path());
    assert_eq!(report.behind, [PUSH_TO_RELEASE], "{report:?}");
    assert_eq!(
        entry_of(dir.path(), PUSH_TO_RELEASE).behind,
        [".github/dependabot.yml changed"]
    );
}

#[test]
fn a_repository_without_workflow_files_has_no_notes_about_them() {
    let dir = fixture();
    run_settled(dir.path());
    let notes = notes_of(dir.path());
    assert!(
        notes
            .keys()
            .all(|p| !p.contains("CI Workflow") && !p.contains("From Push to Release")),
        "{:?}",
        notes.keys()
    );
    let meta = VaultMeta::load(&dir.path().join("obsidian")).unwrap();
    assert!(
        meta.notes
            .values()
            .all(|e| e.kind != cw_vault::NoteKind::Workflow && e.id != "ops:push-to-release")
    );
    // A workflow file added later brings its notes, and removing it takes
    // them away again.
    write(dir.path(), CI_FILE, CI_TEXT);
    let added = run(dir.path());
    assert_eq!(added.link_rate, 1.0, "{added:?}");
    assert!(notes_of(dir.path()).contains_key(CI_WORKFLOW));
    fs::remove_file(dir.path().join(CI_FILE)).unwrap();
    run(dir.path());
    assert_eq!(notes_of(dir.path()).keys().collect::<Vec<_>>(), {
        notes.keys().collect::<Vec<_>>()
    });
}

#[test]
fn the_workflow_notes_wait_for_an_agent_and_name_its_sections() {
    let dir = ci_fixture();
    run(dir.path());
    let root = dir.path();
    let queue = cw_wiki::explanations::queue(
        root,
        &cw_wiki::explanations::Scope {
            limit: Some(500),
            ..Default::default()
        },
    )
    .unwrap();
    for path in [CI_WORKFLOW, RELEASE_WORKFLOW, PUSH_TO_RELEASE] {
        let waiting = queue
            .notes
            .iter()
            .find(|n| n.path == path)
            .unwrap_or_else(|| panic!("{path} does not wait"));
        assert_eq!(waiting.why, cw_wiki::explanations::Why::Unexplained);
    }
    let brief = cw_wiki::explanations::brief(root, CI_WORKFLOW).unwrap();
    let yours: Vec<&str> = brief.yours.iter().map(|y| y.heading.as_str()).collect();
    assert_eq!(yours, ["What it checks", "When it fails", "Run it locally"]);
    assert!(
        brief.sources.iter().any(|s| s.path == SETUP_ACTION),
        "{:?}",
        brief.sources
    );
    for heading in ["Source", "Triggers", "Jobs", "See also"] {
        assert!(
            brief.rules.iter().any(|r| r == heading),
            "{:?}",
            brief.rules
        );
    }
}

#[test]
fn line_ends_change_no_workflow_note() {
    let source = ci_fixture();
    let notes: Vec<_> = ["\n", "\r\n"]
        .iter()
        .map(|ending| {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path().join("repo");
            copy_with_line_ends(source.path(), &root, ending);
            run(&root);
            (dir, notes_of(&root))
        })
        .collect();
    assert!(notes[0].1.contains_key(CI_WORKFLOW));
    assert!(notes[0].1.contains_key(PUSH_TO_RELEASE));
    assert_eq!(notes[0].1, notes[1].1);
}

#[test]
fn a_yaml_file_is_a_workflow_and_a_file_in_a_subfolder_is_not() {
    let dir = ci_fixture();
    write(
        dir.path(),
        ".github/workflows/deploy.yaml",
        "on: workflow_dispatch\njobs:\n  ship:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo build\n",
    );
    write(
        dir.path(),
        ".github/workflows/sub/nested.yml",
        "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n",
    );
    write(dir.path(), ".github/workflows/README.md", "Notes.\n");
    let first = run_settled(dir.path());
    let notes = notes_of(dir.path());
    let deploy = notes
        .get("05-Operations/CI Workflow (deploy.yaml).md")
        .expect("the .yaml file has its note");
    assert!(deploy.contains("- `workflow_dispatch`\n"), "{deploy}");
    assert!(
        notes
            .keys()
            .all(|p| !p.contains("nested") && !p.contains("README"))
    );
    assert_eq!(
        notes.keys().filter(|p| p.contains("CI Workflow")).count(),
        3
    );
    assert!(first.written.len() > 3);
}

const LUA_FILES: [(&str, &str); 6] = [
    ("tools/a.lua", "local function a() return 1 end\nreturn a\n"),
    ("tools/b.lua", "local function b() return 2 end\nreturn b\n"),
    ("tools/c.lua", "local function c() return 3 end\nreturn c\n"),
    ("tools/d.lua", "local function d() return 4 end\nreturn d\n"),
    ("tools/e.lua", "local function e() return 5 end\nreturn e\n"),
    ("build.lua", "local function f() return 6 end\nreturn f\n"),
];

#[test]
fn a_script_links_to_the_note_of_its_folder_or_its_unit() {
    let mut files: Vec<(&str, &str)> = LUA_FILES.to_vec();
    files.push((
        ".github/workflows/lua.yml",
        "on: push\njobs:\n  go:\n    runs-on: ubuntu-latest\n    steps:\n      - run: lua tools/c.lua && lua build.lua\n",
    ));
    let (_dir, root) = named_repo("luarepo", &files);
    run_settled(&root);
    let note = read(
        &root.join("obsidian"),
        "05-Operations/CI Workflow (lua.yml).md",
    );
    assert!(
        note.contains(
            "- `go`: Runs on `ubuntu-latest`. Points at [[Tools Folder]] and [[luarepo]].\n"
        ),
        "{note}"
    );

    // A script inside a Rust crate is linked to the crate's note.
    let dir = ci_fixture();
    write(dir.path(), "crates/engine/gen.sh", "echo gen\n");
    write(
        dir.path(),
        ".github/workflows/gen.yml",
        "on: push\njobs:\n  gen:\n    runs-on: ubuntu-latest\n    steps:\n      - run: bash crates/engine/gen.sh\n",
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (gen.yml).md",
    );
    assert!(note.contains("Points at [[engine]]."), "{note}");
}

#[test]
fn a_source_file_whose_name_holds_a_backtick_does_not_fail_the_lint() {
    let mut files: Vec<(&str, &str)> = LUA_FILES.to_vec();
    files.push((
        "tools/a`b #x`.lua",
        "local function g() return 7 end\nreturn g\n",
    ));
    files.push((
        "tools/c`d [[x]] `.lua",
        "local function h() return 8 end\nreturn h\n",
    ));
    let (_dir, root) = named_repo("luarepo", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let map = read(&vault, "01-Core/luarepo/tools/Tools Folder.md");
    assert!(map.contains("- `tools/a'b #x'.lua`"), "{map}");
    assert!(map.contains("- `tools/c'd [[x]] '.lua`"), "{map}");
}

#[test]
fn a_folder_named_with_marks_gets_a_note_the_lint_and_its_links_accept() {
    let mut owned: Vec<(String, String)> = Vec::new();
    for dir in ["tools", "tools/a`b", "tools/a%%b", "tools/$x$"] {
        for n in 0..5 {
            owned.push((
                format!("{dir}/f{n}.lua"),
                format!("local function f{n}() return {n} end\nreturn f{n}\n"),
            ));
        }
    }
    let files: Vec<(&str, &str)> = owned
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let (_dir, root) = named_repo("luarepo", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    let titles: Vec<String> = meta
        .notes
        .values()
        .map(|e| {
            e.path
                .rsplit('/')
                .next()
                .unwrap()
                .trim_end_matches(".md")
                .to_string()
        })
        .collect();
    for title in ["A'b Folder", "A b Folder", "X Folder"] {
        assert!(titles.iter().any(|t| t == title), "{title}: {titles:?}");
    }
    let tools = read(&vault, "01-Core/luarepo/tools/Tools Folder.md");
    for link in ["[[A'b Folder]]", "[[A b Folder]]", "[[X Folder]]"] {
        assert!(tools.contains(link), "{link}: {tools}");
    }
}

#[test]
fn a_workflow_with_a_long_working_folder_and_many_commands_renders() {
    let dir = fixture();
    let folder = format!("{}a", "a/".repeat(499));
    assert_eq!(folder.len(), 999);
    let commands = vec!["x"; 5_000].join("; ");
    write(
        dir.path(),
        ".github/workflows/long.yml",
        &format!(
            "on: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    defaults:\n      run:\n        working-directory: {folder}\n    steps:\n      - run: {commands}\n"
        ),
    );
    let started = std::time::Instant::now();
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (long.yml).md",
    );
    assert!(note.contains("1 job, started by `push`"), "{note}");
    assert!(started.elapsed().as_secs() < 60);
}

#[test]
fn a_workflow_with_an_empty_name_is_not_called_empty() {
    let dir = fixture();
    write(
        dir.path(),
        ".github/workflows/blank.yml",
        "name: \"\"\non: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n",
    );
    write(
        dir.path(),
        ".github/workflows/hidden.yml",
        "name: \"\\u200b\\u200b\"\non: push\njobs:\n  a:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n",
    );
    run_settled(dir.path());
    for file in ["blank.yml", "hidden.yml"] {
        let note = read(
            &dir.path().join("obsidian"),
            &format!("05-Operations/CI Workflow ({file}).md"),
        );
        assert!(
            note.contains(&format!(
                "> GitHub Actions workflow in `.github/workflows/{file}`: 1 job, started by `push`."
            )),
            "{note}"
        );
        assert!(!note.contains("(empty)"), "{note}");
    }
}

/// A small Python package for the tests about odd file names.
fn py_files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "pyproject.toml",
            "[project]\nname = \"shop\"\ndependencies = []\n",
        ),
        ("shop/__init__.py", "\"\"\"Order handling.\"\"\"\n"),
        (
            "shop/pricing.py",
            "\"\"\"Price arithmetic.\"\"\"\n\n\ndef total(items):\n    \"\"\"Sum of all order lines.\"\"\"\n    return sum(items)\n\n\ndef tax(amount):\n    return amount * 0.2\n\n\nclass Price:\n    \"\"\"A price.\"\"\"\n\n    def add(self, other):\n        return other\n",
        ),
        (
            "shop/orders.py",
            "\"\"\"Orders.\"\"\"\nfrom shop.pricing import total\n\n\nclass OrderBook:\n    \"\"\"Holds orders.\"\"\"\n\n    def add(self, quantity):\n        return total([quantity])\n",
        ),
        (
            "tests/test_pricing.py",
            "from shop.pricing import total\n\n\ndef test_total():\n    assert total([1]) == 1\n",
        ),
    ]
}

#[test]
fn a_workflow_file_whose_name_holds_a_backtick_does_not_fail_the_lint_in_build_and_test() {
    let mut files = py_files();
    files.push((
        ".github/workflows/a`b #x`.yml",
        "on: push\njobs:\n  t:\n    runs-on: ubuntu-latest\n    steps:\n      - run: pytest\n",
    ));
    let (_dir, root) = named_repo("pyshop", &files);
    run_settled(&root);
    let ops = read(&root.join("obsidian"), "05-Operations/Build and Test.md");
    assert!(ops.contains("- `.github/workflows/a'b #x'.yml`"), "{ops}");
    assert!(
        ops.contains("from `.github/workflows/a'b #x'.yml`."),
        "{ops}"
    );
}

#[test]
fn source_and_test_files_with_odd_names_do_not_fail_the_lint() {
    let mut files = py_files();
    files.push((
        "shop/a`b #x`.py",
        "\"\"\"Odd one.\"\"\"\n\n\ndef odd(items):\n    return items\n",
    ));
    // Enough tests for a suite note of its own, beside another test file.
    let odd_tests = format!(
        "from shop.pricing import total\n\n\n{}",
        (0..40)
            .map(|n| format!("def test_odd{n}():\n    assert total([2]) == 2\n"))
            .collect::<Vec<_>>()
            .join("\n\n")
    );
    files.push(("tests/test_a`b #x`.py", odd_tests.as_str()));
    let (_dir, root) = named_repo("pyshop", &files);
    run_settled(&root);
    let vault = root.join("obsidian");
    let meta = VaultMeta::load(&vault).unwrap();
    for entry in meta.notes.values() {
        for line in read(&vault, &entry.path).lines() {
            assert!(
                !line.contains("`shop/a`b") && !line.contains("`tests/test_a`b"),
                "{}: raw backtick name: {line}",
                entry.path
            );
        }
    }
    // The odd test file has a suite note of its own, which lists it, and the
    // unit's note and a code note's "Tested by" link to that note.
    let suite = read(&vault, "01-Core/shop/Tests of shop (test_a'b x'.py).md");
    assert!(
        suite.contains("- `tests/test_a'b #x'.py` — 40 tests"),
        "{suite}"
    );
    let link = "[[Tests of shop (test_a'b x'.py)]]";
    let unit = read(&vault, "01-Core/shop/shop.md");
    assert!(unit.contains(link), "{unit}");
    let pricing = read(&vault, "01-Core/shop/Pricing Module.md");
    assert!(
        pricing.contains(&format!("- {link} — `tests/test_a'b #x'.py`")),
        "{pricing}"
    );
}

#[test]
fn a_unit_whose_folder_name_holds_a_backtick_syncs_clean() {
    let (_dir, root) = named_repo(
        "pyshop",
        &[
            (
                "a`b/pyproject.toml",
                "[project]\nname = \"a`b\"\ndependencies = []\n",
            ),
            ("a`b/shop/__init__.py", "\"\"\"Order handling.\"\"\"\n"),
            (
                "a`b/shop/pricing.py",
                "\"\"\"Price arithmetic.\"\"\"\n\n\ndef total(items):\n    return sum(items)\n",
            ),
            (
                "a`b/tests/test_pricing.py",
                "from shop.pricing import total\n\n\ndef test_total():\n    assert total([1]) == 1\n",
            ),
        ],
    );
    run_settled(&root);
}

fn workflow_with_jobs(jobs: usize, steps: usize) -> String {
    let mut text = String::from("on: push\njobs:\n");
    for i in 0..jobs {
        text.push_str(&format!("  j{i}:\n    runs-on: ubuntu-latest\n"));
        if i > 0 {
            text.push_str(&format!("    needs: j{}\n", i - 1));
        }
        text.push_str("    steps:\n");
        for s in 0..steps {
            text.push_str(&format!("      - run: echo s{s}\n"));
        }
    }
    text
}

#[test]
fn a_workflow_note_lists_at_most_thirty_jobs_and_twenty_steps() {
    let dir = fixture();
    write(
        dir.path(),
        ".github/workflows/big.yml",
        &workflow_with_jobs(31, 21),
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (big.yml).md",
    );
    assert!(note.contains("\n- and 1 more\n"), "{note}");
    assert_eq!(
        note.matches("\n  - and 1 more").count(),
        30,
        "one for each job"
    );
    let nodes = note
        .lines()
        .filter(|l| l.starts_with("    n") && l.contains("[\""))
        .count();
    assert_eq!(nodes, 30, "{note}");
    assert!(!note.contains("n30"), "{note}");
    assert!(note.contains("> GitHub Actions workflow in `.github/workflows/big.yml`: 31 jobs,"));
}

#[test]
fn the_guide_cites_the_ten_workflow_files_with_the_most_jobs() {
    let dir = fixture();
    for i in 1..=11 {
        let jobs = match i {
            5 => 3,
            11 => 2,
            _ => 1,
        };
        write(
            dir.path(),
            &format!(".github/workflows/w{i:02}.yml"),
            &workflow_with_jobs(jobs, 1),
        );
    }
    run_settled(dir.path());
    let entry = entry_of(dir.path(), PUSH_TO_RELEASE);
    let sources: Vec<&str> = entry.sources.iter().map(|s| s.path.as_str()).collect();
    let expected: Vec<String> = [5, 11, 1, 2, 3, 4, 6, 7, 8, 9]
        .iter()
        .map(|i| format!(".github/workflows/w{i:02}.yml"))
        .collect();
    assert_eq!(sources, expected);
    // Every file still has its note and its line in the guide.
    let guide = read(&dir.path().join("obsidian"), PUSH_TO_RELEASE);
    assert!(guide.contains("[[CI Workflow (w10.yml)]]"), "{guide}");
}

#[test]
fn a_job_that_calls_a_workflow_that_cannot_be_read_links_to_its_note() {
    let dir = ci_fixture();
    write(dir.path(), ".github/workflows/broken.yml", "jobs: [oops\n");
    write(
        dir.path(),
        ".github/workflows/caller.yml",
        "on: push\njobs:\n  call:\n    uses: ./.github/workflows/broken.yml\n    secrets: inherit\n",
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (caller.yml).md",
    );
    assert!(
        note.contains("- `call`: Calls [[CI Workflow (broken.yml)]]. Passes on all its secrets.\n"),
        "{note}"
    );
}

#[test]
fn what_a_workflow_file_holds_is_shown_as_it_is_and_never_too_long() {
    let dir = ci_fixture();
    let long = "b".repeat(10_000);
    write(
        dir.path(),
        ".github/workflows/odd.yml",
        &format!(
            "on:\n  push:\n    branches: ['{long}']\nenv:\n  A: 1\n  B: 2\njobs:\n  big:\n    runs-on: '{long}'\n    strategy:\n      matrix: ${{{{ fromJSON(needs.x.outputs.m) }}}}\n    secrets:\n      TOKEN: x\n    steps:\n      - run: echo hi\n  inherit:\n    uses: org/repo/.github/workflows/x.yml@v1\n    secrets: inherit\n"
        ),
    );
    run_settled(dir.path());
    let note = read(
        &dir.path().join("obsidian"),
        "05-Operations/CI Workflow (odd.yml).md",
    );
    for line in note.lines() {
        assert!(line.chars().count() < 400, "{}", line.chars().count());
    }
    assert!(
        note.contains(&format!("branches: `{}…`.", "b".repeat(120))),
        "{note}"
    );
    assert!(
        note.contains("## Jobs\n\nEnvironment variables for every job: `A` and `B`.\n\n- `big`:"),
        "{note}"
    );
    assert!(
        note.contains(" Matrix: `${{ fromJSON(needs.x.outputs.m) }}`."),
        "{note}"
    );
    assert!(note.contains(" Secrets: `TOKEN`."), "{note}");
    assert!(
        note.contains(
            "- `inherit`: Calls `org/repo/.github/workflows/x.yml@v1`. Passes on all its secrets.\n"
        ),
        "{note}"
    );
}
