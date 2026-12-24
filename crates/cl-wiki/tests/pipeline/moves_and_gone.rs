use super::*;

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
        [cl_wiki::Moved {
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
    assert_eq!(kept_gone(&report), [(PRICE, cl_vault::Gone::Unsaved)]);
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

/// Make the engine's `pricing.rs` its library's root file, as a manifest may
/// name one: the code there stays, and only its ids lose the module's name.
fn make_pricing_the_engines_root(root: &Path) {
    write(
        root,
        "crates/engine/Cargo.toml",
        "[package]\nname = \"engine\"\n\n[lib]\npath = \"src/pricing.rs\"\n",
    );
}

/// The crate `cash`, with a module and a type named like the engine's.
fn add_cash_with_a_pricing_module(root: &Path) {
    write(
        root,
        "crates/cash/Cargo.toml",
        "[package]\nname = \"cash\"\n",
    );
    write(
        root,
        "crates/cash/src/lib.rs",
        "//! Cash types.\npub mod pricing;\n",
    );
    write(
        root,
        "crates/cash/src/pricing.rs",
        "//! Coins.\n\n/// A price in coins.\npub struct Price(pub u32);\n",
    );
}

/// Only the name of a subject in the wiki changed: its code is where it was.
/// A namesake that is new in another crate does not make that unclear, and
/// nothing an agent wrote became doubtful. The note stays although nothing
/// uses the type under its new name, which alone would earn it no note.
#[test]
fn a_subject_with_a_new_id_in_the_same_file_did_not_move() {
    let dir = explained_price();
    let root = dir.path();
    let vault = root.join("obsidian");
    assert_eq!(entry_of(root, PRICE).id, "type:engine::pricing::Price");
    make_pricing_the_engines_root(root);
    add_cash_with_a_pricing_module(root);

    let report = run(root);
    let entry = entry_of(root, PRICE);
    assert_eq!(entry.id, "type:engine::Price", "{report:?}");
    assert!(entry.explained.is_some());
    assert!(read(&vault, PRICE).contains(PRICE_WORKS));
    assert!(entry.behind.is_empty(), "{:?}", entry.behind);
    assert!(report.behind.is_empty(), "{report:?}");
    // Nothing moved, so the report names no move.
    assert!(
        report.moved.is_empty() && report.possible_moves.is_empty(),
        "{report:?}"
    );
    let meta = VaultMeta::load(&vault).unwrap();
    assert_eq!(meta.notes["type:cash::pricing::Price"].explained, None);
    assert_eq!(report.link_rate, 1.0);
}

/// A module is its file. When the file is still there, a new module of the
/// same name elsewhere is another one, and what was written of the first
/// says nothing of it.
#[test]
fn a_module_whose_file_stays_is_not_the_new_one_of_its_name() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    run(root);
    explain(
        root,
        PRICING_MODULE,
        &[("How it works", "The engine counts in ticks.")],
        "",
    );
    make_pricing_the_engines_root(root);
    add_cash_with_a_pricing_module(root);

    let report = run(root);
    let meta = VaultMeta::load(&vault).unwrap();
    let cash = &meta.notes["mod:cash::pricing"];
    assert_eq!(cash.explained, None, "{report:?}");
    assert!(!read(&vault, &cash.path).contains("counts in ticks"));
    assert!(
        report.moved.is_empty() && report.possible_moves.is_empty(),
        "{report:?}"
    );
    // What the agent wrote is not lost: git does not hold it.
    assert_eq!(
        kept_gone(&report),
        [(PRICING_MODULE, cl_vault::Gone::Unsaved)]
    );
    assert!(read(&vault, PRICING_MODULE).contains("counts in ticks"));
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
/// 'pricing module' is used by both ...". Its old name came from its old
/// folder, so it takes its new folder's, as a fresh generation names it.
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
    let kept = "01-Core/money/Pricing Module (money).md";
    assert_eq!(
        report.moved,
        [cl_wiki::Moved {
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

const SHOP_PRICING: &str = "01-Core/shop/Pricing Module (shop).md";
const STORE_PRICING: &str = "01-Core/store/Pricing Module (store).md";
const SHOP_WORKS: &str = "The shop rounds every price to a whole coin before it shows it.";

/// The fixture with a second package `shop` whose `pricing` module is the
/// namesake of the engine's, so the registry names its note
/// `Pricing Module (shop)`; that note explained, a link to it in the
/// explanation of `Price`, all committed, and then the package renamed to
/// `store` with `git mv` and committed. Returns the engine's module note.
fn shop_renamed_to_store(root: &Path) -> String {
    let vault = root.join("obsidian");
    write(
        root,
        "crates/shop/Cargo.toml",
        "[package]\nname = \"shop\"\n",
    );
    write(
        root,
        "crates/shop/src/lib.rs",
        "//! The shop.\npub mod pricing;\n",
    );
    write(
        root,
        "crates/shop/src/pricing.rs",
        "//! Shop prices.\n\n/// Round a price to whole coins.\npub fn round(ticks: u64) -> u64 { ticks }\n",
    );
    run(root);
    assert!(vault.join(SHOP_PRICING).exists() && vault.join(PRICING_MODULE).exists());
    explain(root, SHOP_PRICING, &[("How it works", SHOP_WORKS)], "");
    let link = format!("{PRICE_WORKS} The shop shows it through [[Pricing Module (shop)]].");
    explain(root, PRICE, &[("How it works", &link)], "");
    git(root, &["init", "-q", "-b", "main"]);
    commit_all(root, "code and wiki");
    let engine = read(&vault, PRICING_MODULE);

    git(root, &["mv", "crates/shop", "crates/store"]);
    write(
        root,
        "crates/store/Cargo.toml",
        "[package]\nname = \"store\"\n",
    );
    commit_all(root, "rename the shop to store");
    engine
}

/// The note of the store's `pricing` module is `STORE_PRICING`, with its
/// explanation, and the link to it in the explanation of `Price` leads
/// there; the engine's namesake is as it was, and a second run settles.
fn assert_named_after_store(root: &Path, report: &Report, engine: &str) {
    let vault = root.join("obsidian");
    let note = read(&vault, STORE_PRICING);
    assert!(note.contains("# Pricing Module (store)\n"), "{note}");
    assert!(note.contains(SHOP_WORKS), "{note}");
    assert!(!note.contains("(shop)"), "{note}");
    assert_eq!(entry_of(root, STORE_PRICING).id, "mod:store::pricing");
    let price = read(&vault, PRICE);
    assert!(price.contains("[[Pricing Module (store)]]"), "{price}");
    assert!(!price.contains("(shop)"), "{price}");
    assert_eq!(read(&vault, PRICING_MODULE), engine);
    assert_eq!(report.link_rate, 1.0, "{report:?}");

    let again = run(root);
    assert!(
        again.written.is_empty()
            && again.merged.is_empty()
            && again.moved.is_empty()
            && again.removed.is_empty(),
        "{again:?}"
    );
}

/// A package renamed with `git mv` keeps the notes of its modules, but a
/// note whose name the registry made unique with the package's folder
/// (`Pricing Module (shop)`) must take the package's new name, as a fresh
/// generation would name it: before the fix it kept `(shop)` in the new
/// folder. Its explanation stays and a link an agent wrote to it follows.
#[test]
fn a_moved_note_named_after_its_old_package_takes_the_new_name() {
    let dir = fixture();
    let root = dir.path();
    let engine = shop_renamed_to_store(root);

    let report = run(root);
    // The note of the package itself goes with it.
    let moves = [
        ("01-Core/shop/shop.md", "01-Core/store/store.md"),
        (SHOP_PRICING, STORE_PRICING),
    ]
    .map(|(from, to)| cl_wiki::Moved {
        from: from.into(),
        to: to.into(),
    });
    assert_eq!(report.moved, moves, "{report:?}");
    assert!(!root.join("obsidian").join(SHOP_PRICING).exists());
    assert_named_after_store(root, &report, &engine);
}

/// Where an older CodeLore left the carried note: in the new folder under
/// the old name.
const LEFT_PRICING: &str = "01-Core/store/Pricing Module (shop).md";

/// A vault an older CodeLore synced after the rename holds the carried note
/// under its old name in the new folder, and the links to it by that name.
/// The next sync gives it its new folder's name.
#[test]
fn a_note_an_older_sync_carried_takes_its_new_folders_name() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    let engine = shop_renamed_to_store(root);
    run(root);
    // Make the vault what the older sync wrote: the old name everywhere.
    let mut meta = VaultMeta::load(&vault).unwrap();
    for entry in meta.notes.values_mut() {
        let text = read(&vault, &entry.path);
        let old = text.replace("Pricing Module (store)", "Pricing Module (shop)");
        if entry.path == STORE_PRICING {
            fs::remove_file(vault.join(STORE_PRICING)).unwrap();
            entry.path = LEFT_PRICING.into();
        } else if old == text {
            continue;
        }
        write(&vault, &entry.path, &old);
        entry.body_hash = cl_vault::body_hash(&old);
        // The facts of `Price` never named the note: only its explanation.
        if entry.path != PRICE {
            entry.input_hash = "rendered by an older sync".into();
        }
    }
    meta.save(&vault).unwrap();
    commit_all(root, "the wiki as an older sync left it");

    let report = run(root);
    assert_eq!(
        report.moved,
        [cl_wiki::Moved {
            from: LEFT_PRICING.into(),
            to: STORE_PRICING.into()
        }],
        "{report:?}"
    );
    assert!(!vault.join(LEFT_PRICING).exists());
    assert_named_after_store(root, &report, &engine);
}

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
            (PRICE, cl_vault::Gone::Unsaved),
            (PRICING_MODULE, cl_vault::Gone::Unsaved)
        ]
    );
    assert_eq!(read(&vault, PRICE), explained);
    assert_eq!(read(&vault, PRICING_MODULE), edited);
    assert!(vault.join("01-Core/engine/Price.openui").exists());
    assert_eq!(
        entry_of(dir.path(), PRICE).gone,
        Some(cl_vault::Gone::Unsaved)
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
            (PRICE, cl_vault::Gone::Uncommitted),
            (PRICING_MODULE, cl_vault::Gone::Uncommitted)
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
    // The note edited by hand goes: git has it.
    assert!(
        report.removed.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );
    assert!(!vault.join(PRICING_MODULE).exists());
    assert_eq!(report.link_rate, 1.0);
    // An explanation is never deleted by a sync: the explained note waits
    // in the retire proposal, with the file it was written from.
    assert!(!report.removed.iter().any(|p| p == PRICE), "{report:?}");
    assert_eq!(kept_gone(&report), [(PRICE, cl_vault::Gone::Pending)]);
    assert!(read(&vault, PRICE).contains(PRICE_WORKS));
    let retire: Vec<proposal::Proposal> = proposal::list(&vault)
        .unwrap()
        .into_iter()
        .filter(|p| p.kind == cl_vault::ProposalKind::Retire)
        .collect();
    assert_eq!(retire.len(), 1, "{retire:?}");
    assert_eq!(retire[0].retire[0].path, PRICE);
    assert_eq!(retire[0].retire[0].cited, ["crates/engine/src/pricing.rs"]);

    // Approving it deletes the note and its pictures.
    cl_wiki::explanations::approve(dir.path(), &retire[0].id).unwrap();
    assert!(!vault.join(PRICE).exists());
    assert!(!vault.join("01-Core/engine/Price.openui").exists());
    assert!(VaultMeta::load(&vault).unwrap().by_path(PRICE).is_none());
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
    assert_eq!(kept_gone(&report), [(PRICE, cl_vault::Gone::Unsaved)]);
    assert_eq!(read(&vault, PRICE), edited);
    assert!(
        report.removed.iter().any(|p| p == PRICING_MODULE),
        "{report:?}"
    );

    // Once it is committed, the next run proposes to retire it.
    commit_all(dir.path(), "wiki");
    let report = run(dir.path());
    assert_eq!(kept_gone(&report), [(PRICE, cl_vault::Gone::Pending)]);
    assert!(vault.join(PRICE).exists());
}

const ENGINE: &str = "01-Core/engine/engine.md";
const MATCHER: &str = "01-Core/matcher/matcher.md";
const ENGINE_WORKS: &str = "The engine keeps one book for each market and matches as orders come.";

/// Name the package in `folder` `matcher`, and its user with it.
fn name_the_engine_matcher(root: &Path, folder: &str) {
    write(
        root,
        &format!("{folder}/Cargo.toml"),
        "[package]\nname = \"matcher\"\ndescription = \"Order matching engine\"\n",
    );
    write(
        root,
        "crates/cli/Cargo.toml",
        &format!(
            "[package]\nname = \"cli\"\n[dependencies]\nmatcher = {{ path = \"../../{folder}\" }}\n"
        ),
    );
    let main = read(root, "crates/cli/src/main.rs").replace("engine::", "matcher::");
    write(root, "crates/cli/src/main.rs", &main);
}

fn assert_quiet(report: &Report) {
    assert!(
        report.written.is_empty()
            && report.merged.is_empty()
            && report.moved.is_empty()
            && report.removed.is_empty(),
        "{report:?}"
    );
}

/// A crate that only got another name in its manifest is the same crate: its
/// note, with what an agent wrote in it, takes the new name, and so does a
/// link of the agent's to it. It did not move, so nothing in it is doubtful
/// for that.
#[test]
fn an_explained_crate_note_follows_its_crate_to_a_new_name() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    run(root);
    explain(root, ENGINE, &[("How it works", ENGINE_WORKS)], "");
    let link = format!("{PRICE_WORKS} The [[engine]] counts in it.");
    explain(root, PRICE, &[("How it works", &link)], "");
    name_the_engine_matcher(root, "crates/engine");

    let report = run(root);
    assert!(
        report.moved.contains(&cl_wiki::Moved {
            from: ENGINE.into(),
            to: MATCHER.into()
        }),
        "{report:?}"
    );
    assert!(!vault.join(ENGINE).exists(), "{report:?}");
    let note = read(&vault, MATCHER);
    assert!(
        note.contains("# matcher\n") && note.contains(ENGINE_WORKS),
        "{note}"
    );
    let entry = entry_of(root, MATCHER);
    assert_eq!(entry.id, "crate:matcher");
    assert!(entry.explained.is_some());
    assert!(
        !entry
            .behind
            .iter()
            .any(|line| line.starts_with("its subject moved")),
        "{:?}",
        entry.behind
    );
    let price = read(&vault, "01-Core/matcher/Price.md");
    assert!(price.contains("The [[matcher]] counts"), "{price}");
    assert!(report.kept_gone.is_empty() && report.possible_moves.is_empty());
    assert_eq!(report.link_rate, 1.0, "{report:?}");
    assert_quiet(&run(root));
}

/// What the owner wrote into the note of a crate stays in it as well: the
/// new facts wait in a proposal, as for every note its owner edited.
#[test]
fn a_crate_note_its_owner_edited_follows_the_renamed_crate() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    run(root);
    let edited = read(&vault, ENGINE).replace("## See also", "My own remark.\n\n## See also");
    write(&vault, ENGINE, &edited);
    git(root, &["init", "-q", "-b", "main"]);
    commit_all(root, "code and wiki");
    name_the_engine_matcher(root, "crates/engine");
    commit_all(root, "rename the engine to matcher");

    let report = run(root);
    assert!(!report.removed.iter().any(|p| p == ENGINE), "{report:?}");
    assert_eq!(read(&vault, MATCHER), edited);
    assert!(report.proposed.iter().any(|p| p == MATCHER), "{report:?}");
}

/// A crate whose folder was renamed with it has another manifest, but git saw
/// its files move.
#[test]
fn a_crate_note_follows_the_files_git_saw_move() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    run(root);
    explain(root, ENGINE, &[("How it works", ENGINE_WORKS)], "");
    git(root, &["init", "-q", "-b", "main"]);
    commit_all(root, "code and wiki");
    git(root, &["mv", "crates/engine", "crates/matcher"]);
    name_the_engine_matcher(root, "crates/matcher");
    commit_all(root, "rename the engine and its folder");

    let report = run(root);
    let entry = entry_of(root, MATCHER);
    assert_eq!(entry.id, "crate:matcher", "{report:?}");
    assert!(read(&vault, MATCHER).contains(ENGINE_WORKS));
    // Its files are elsewhere: an agent must look again.
    assert!(
        entry
            .behind
            .iter()
            .any(|line| line == "its subject moved from `crates/engine/Cargo.toml`"),
        "{:?}",
        entry.behind
    );
    assert!(!vault.join(ENGINE).exists());
}

/// The new name of a crate may be another note's. Its own name would name a
/// crate that is no more, so it takes the name a fresh generation gives it.
#[test]
fn a_renamed_crate_whose_name_is_taken_is_told_apart_by_its_folder() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    run(root);
    explain(root, ENGINE, &[("How it works", ENGINE_WORKS)], "");
    let own = "# matcher\n\nMy notes on matching.\n";
    write(&vault, "06-Notes/matcher.md", own);
    name_the_engine_matcher(root, "crates/engine");

    let report = run(root);
    let note = read(&vault, "01-Core/matcher/matcher (matcher).md");
    assert!(note.contains(ENGINE_WORKS), "{report:?}");
    assert_eq!(read(&vault, "06-Notes/matcher.md"), own);
    assert_eq!(report.link_rate, 1.0, "{report:?}");
}

/// A crate that is gone and one that is new, in the same sync, are two crates
/// for all anyone knows: nothing is carried over, and nothing says that the
/// one may be the other.
#[test]
fn the_note_of_a_removed_crate_does_not_go_to_a_new_one() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    write(
        root,
        "crates/shop/Cargo.toml",
        "[package]\nname = \"shop\"\n",
    );
    write(
        root,
        "crates/shop/src/lib.rs",
        "//! The shop.\n\n/// Open the shop.\npub fn open() {}\n",
    );
    run(root);
    let shop = "01-Core/shop/shop.md";
    explain(root, shop, &[("How it works", SHOP_WORKS)], "");
    fs::remove_dir_all(root.join("crates/shop")).unwrap();
    write(
        root,
        "crates/bakery/Cargo.toml",
        "[package]\nname = \"bakery\"\n",
    );
    write(
        root,
        "crates/bakery/src/lib.rs",
        "//! The bakery.\n\n/// Bake a loaf.\npub fn bake() {}\n",
    );

    let report = run(root);
    assert_eq!(kept_gone(&report), [(shop, cl_vault::Gone::Unsaved)]);
    assert!(
        report.moved.is_empty() && report.possible_moves.is_empty(),
        "{report:?}"
    );
    assert!(!read(&vault, "01-Core/bakery/bakery.md").contains(SHOP_WORKS));
}

/// Several packages can share one manifest, as CMake's targets do. The same
/// manifest then says nothing of which of them a new one was.
#[test]
fn a_manifest_of_several_packages_tells_no_rename() {
    let cmake = |tools: &[&str]| {
        let targets: String = tools
            .iter()
            .map(|tool| format!("add_executable({tool} {tool}/main.c)\n"))
            .collect();
        format!("project(tools C)\n{targets}")
    };
    let main = "int step(int x) { return x + 1; }\n\nint main(void) { return step(1); }\n";
    let (_dir, root) = named_repo(
        "tools",
        &[
            ("CMakeLists.txt", &cmake(&["pack", "send"])),
            ("pack/main.c", main),
            ("send/main.c", main),
        ],
    );
    run(&root);
    let vault = root.join("obsidian");
    let pack = "01-Core/pack/pack.md";
    assert_eq!(
        entry_of(&root, pack).sources[0].path,
        "CMakeLists.txt",
        "the two share their manifest"
    );
    explain(
        &root,
        pack,
        &[("How it works", "It packs the parcels.")],
        "",
    );
    fs::remove_dir_all(root.join("pack")).unwrap();
    write(&root, "CMakeLists.txt", &cmake(&["send", "weigh"]));
    write(&root, "weigh/main.c", main);

    let report = run(&root);
    assert_eq!(kept_gone(&report), [(pack, cl_vault::Gone::Unsaved)]);
    assert!(!read(&vault, "01-Core/weigh/weigh.md").contains("parcels"));
}

/// The word that says where an explanation stands agrees with the agents'
/// queue, which lists no note whose code is gone: before, the app said of one
/// that it waits for an agent.
#[test]
fn a_note_whose_code_is_gone_waits_for_no_agent() {
    use cl_wiki::query::{Explanation, read_note};
    let dir = explained_price();
    let root = dir.path();
    let vault = root.join("obsidian");
    let edited = read(&vault, PRICING_MODULE) + "\nMy note.\n";
    write(&vault, PRICING_MODULE, &edited);
    change_the_price_comment(root);
    run(root);
    let price = read_note(root, PRICE).unwrap().info;
    assert_eq!(price.explanation, Explanation::Behind);
    assert!(!price.behind.is_empty());

    remove_pricing(root);
    let report = run(root);
    assert_eq!(kept_gone(&report).len(), 2, "{report:?}");
    let module = read_note(root, PRICING_MODULE).unwrap().info;
    assert!(module.gone.is_some());
    assert_eq!(module.explanation, Explanation::None);
    // Who explained the other is still said, and that it is behind is not:
    // there is no code left for it to be behind.
    let price = read_note(root, PRICE).unwrap().info;
    assert_eq!(price.explanation, Explanation::Explained);
    assert_eq!(price.explained_by.as_deref(), Some("test-agent"));
    assert!(price.behind.is_empty(), "{:?}", price.behind);
    let queue = cl_wiki::explanations::every(root, &[]).unwrap();
    assert!(
        queue
            .notes
            .iter()
            .all(|n| n.path != PRICE && n.path != PRICING_MODULE)
    );
}

const CLI_FLOW: &str = "00-Architecture/cli Startup Flow.md";
const TERM_FLOW: &str = "00-Architecture/term Startup Flow.md";
const FLOW_GOTCHA: &str = "- The program ends without a word when the book is empty.";

/// The fixture with the startup flow of its program explained and committed.
fn explained_flow() -> tempfile::TempDir {
    let dir = fixture();
    run(dir.path());
    explain(dir.path(), CLI_FLOW, &[("Gotchas", FLOW_GOTCHA)], "");
    git(dir.path(), &["init", "-q", "-b", "main"]);
    commit_all(dir.path(), "code and wiki");
    dir
}

/// The manifest of the package `name` that uses the engine.
fn write_program(root: &Path, folder: &str, name: &str) {
    write(
        root,
        &format!("{folder}/Cargo.toml"),
        &format!(
            "[package]\nname = \"{name}\"\n[dependencies]\nengine = {{ path = \"../engine\" }}\n"
        ),
    );
}

/// The way a program starts is told by the file it starts in, as a package is
/// by its manifest: under the new name of the package, and where git saw the
/// file go.
#[test]
fn an_explained_startup_flow_follows_the_renamed_program() {
    for moved in [false, true] {
        let dir = explained_flow();
        let root = dir.path();
        let vault = root.join("obsidian");
        if moved {
            git(root, &["mv", "crates/cli", "crates/term"]);
        }
        write_program(
            root,
            if moved { "crates/term" } else { "crates/cli" },
            "term",
        );
        commit_all(root, "rename the program");

        let report = run(root);
        assert!(
            report.moved.contains(&cl_wiki::Moved {
                from: CLI_FLOW.into(),
                to: TERM_FLOW.into()
            }),
            "{report:?}"
        );
        assert!(!vault.join(CLI_FLOW).exists());
        let note = read(&vault, TERM_FLOW);
        assert!(
            note.contains("# term Startup Flow\n") && note.contains(FLOW_GOTCHA),
            "{note}"
        );
        let entry = entry_of(root, TERM_FLOW);
        assert_eq!(entry.id, "flow:startup:term");
        assert_eq!(
            entry
                .behind
                .iter()
                .any(|line| line == "its subject moved from `crates/cli/src/main.rs`"),
            moved,
            "{:?}",
            entry.behind
        );
        assert!(report.kept_gone.is_empty() && report.possible_moves.is_empty());
        assert_eq!(report.link_rate, 1.0, "{report:?}");
        assert_quiet(&run(root));
    }
}

/// A program that went and one that came are two, though each has the only
/// startup flow of its sync.
#[test]
fn the_startup_flow_of_a_removed_program_does_not_go_to_a_new_one() {
    let dir = explained_flow();
    let root = dir.path();
    fs::remove_dir_all(root.join("crates/cli")).unwrap();
    commit_all(root, "drop the program");
    write_program(root, "crates/bench", "bench");
    write(
        root,
        "crates/bench/src/main.rs",
        "//! Measures how fast orders are taken.\nuse engine::book::OrderBook;\nuse engine::pricing::Price;\n\n/// Take a thousand orders and one more.\nfn main() {\n    let price = Price::zero();\n    for _ in 0..1000 {\n        let mut book = OrderBook::new();\n        book.insert(price);\n    }\n}\n",
    );

    let report = run(root);
    assert_eq!(kept_gone(&report), [(CLI_FLOW, cl_vault::Gone::Pending)]);
    assert!(
        report.moved.is_empty() && report.possible_moves.is_empty(),
        "{report:?}"
    );
    let vault = root.join("obsidian");
    assert!(!read(&vault, "00-Architecture/bench Startup Flow.md").contains(FLOW_GOTCHA));
}
