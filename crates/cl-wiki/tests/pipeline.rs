//! End-to-end tests of the generation pipeline on a small fixture repository.

use std::fs;
use std::path::Path;

use cl_parse::scan_repo;
use cl_vault::{Origin, ProposalStatus, VaultMeta, proposal};
use cl_wiki::{Report, analyze, generate};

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
    assert!(vault.join(".codelore/registry.json").exists());
    assert!(
        !book.contains("codelore"),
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
    let map = cl_wiki::query::read_note(dir.path(), "01-Core/engine/_index").unwrap();
    assert_eq!(map.info.path, "01-Core/engine/_index.md");
    // The whole path and a bare name still open their notes.
    let whole = cl_wiki::query::read_note(dir.path(), "01-Core/engine/_index.md").unwrap();
    assert_eq!(whole.info.path, "01-Core/engine/_index.md");
    let named = cl_wiki::query::read_note(dir.path(), "OrderBook").unwrap();
    assert_eq!(named.info.path, "01-Core/engine/OrderBook.md");
    // A path to no note is still not found.
    assert!(cl_wiki::query::read_note(dir.path(), "01-Core/engine/Nothing").is_err());
}

#[test]
fn a_listed_note_whose_file_is_gone_is_not_found() {
    let dir = fixture();
    run(dir.path());
    let file = dir.path().join("obsidian/01-Core/engine/OrderBook.md");
    std::fs::remove_file(&file).unwrap();
    // The entry stays until the next sync, and the list still shows it.
    let listed = cl_wiki::query::list_notes(dir.path()).unwrap();
    assert!(
        listed
            .iter()
            .any(|n| n.path == "01-Core/engine/OrderBook.md")
    );
    let error = cl_wiki::query::read_note(dir.path(), "OrderBook").unwrap_err();
    assert!(matches!(error, cl_core::Error::NotFound(_)), "{error}");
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

fn kept_gone(report: &Report) -> Vec<(&str, cl_vault::Gone)> {
    report
        .kept_gone
        .iter()
        .map(|kept| (kept.path.as_str(), kept.why))
        .collect()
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
        let errors: Vec<_> = cl_vault::lint(
            &text,
            &entry.path,
            entry.kind,
            &registry,
            cl_vault::Mode::Strict,
        )
        .into_iter()
        .filter(|i| i.severity == cl_vault::Severity::Error)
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

/// What a submission does to a note, done by hand: weave the agent's
/// sections into the note on disk, save its pictures beside it, and record
/// in the manifest who explained it and from which files.
fn explain(root: &Path, note: &str, sections: &[(&str, &str)], pictures: &str) {
    let vault = root.join("obsidian");
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(note).unwrap().id.clone();
    let entry = meta.notes.get_mut(&id).unwrap();
    let agent: Vec<cl_vault::Section> = sections
        .iter()
        .map(|(heading, body)| cl_vault::Section {
            heading: heading.to_string(),
            body: body.to_string(),
        })
        .collect();
    let woven = cl_vault::weave(&read(&vault, note), &agent, entry.kind);
    assert!(woven.folded.is_empty(), "{:?}", woven.folded);
    write(&vault, note, &woven.text);
    entry.body_hash = cl_vault::body_hash(&woven.text);
    entry.model = Some("test-agent".into());
    entry.explained = Some(cl_vault::Explained {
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

fn entry_of(root: &Path, note: &str) -> cl_vault::NoteEntry {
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

const PROTECTS: &str = "The tests pin the zero price, which every empty book starts from.";

const TESTING: &str = "05-Operations/Testing.md";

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

/// The picture an agent gave the section `How it works` of the note about
/// `Price`.
const PRICE_PICTURE: &str = "# section: How it works\nroot = Picture([f])\nf = Flow([Step(\"A number of ticks\"), Step(\"One price\")])\n";

#[path = "pipeline/explained.rs"]
mod explained;
#[path = "pipeline/js_python_units.rs"]
mod js_python_units;
#[path = "pipeline/languages_a.rs"]
mod languages_a;
#[path = "pipeline/languages_b.rs"]
mod languages_b;
#[path = "pipeline/links.rs"]
mod links;
#[path = "pipeline/moves_and_gone.rs"]
mod moves_and_gone;
#[path = "pipeline/retire.rs"]
mod retire;
#[path = "pipeline/test_suites.rs"]
mod test_suites;
#[path = "pipeline/testing_notes.rs"]
mod testing_notes;
#[path = "pipeline/unmapped.rs"]
mod unmapped;
#[path = "pipeline/workflows.rs"]
mod workflows;
