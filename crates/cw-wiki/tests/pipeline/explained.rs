use super::*;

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
