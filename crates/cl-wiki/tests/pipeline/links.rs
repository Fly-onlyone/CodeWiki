//! The links between notes: what a note depends on, and what uses it.

use super::*;

/// A crate `data` with the type `Store`, and a crate `panel` that depends on
/// it and has three callers of a method `reload`: `Owner` names `Store`,
/// `Flag` calls it on something from outside the repository, and `Owner`'s
/// second part is in a file of its own that names nothing.
fn stores() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(r, "crates/data/Cargo.toml", "[package]\nname = \"data\"\n");
    write(r, "crates/data/src/lib.rs", "//! Data.\npub mod store;\n");
    write(
        r,
        "crates/data/src/store.rs",
        "//! The store.\n\n/// Keeps rows.\npub struct Store { rows: u32 }\n\nimpl Store {\n    /// Read the rows again.\n    pub fn reload(&mut self) { self.rows += 1; }\n    /// The rows.\n    pub fn rows(&self) -> u32 { self.rows }\n    /// Drop the rows.\n    pub fn forget(&mut self) { self.rows = 0; }\n}\n",
    );
    write(
        r,
        "crates/panel/Cargo.toml",
        "[package]\nname = \"panel\"\n[dependencies]\ndata = { path = \"../data\" }\nsignals = \"1\"\n",
    );
    write(
        r,
        "crates/panel/src/lib.rs",
        "//! The panel.\npub mod flag;\npub mod owner;\n",
    );
    write(
        r,
        "crates/panel/src/flag.rs",
        "//! A flag.\n\n/// Watches a signal of another library.\npub struct Flag { signal: signals::Signal }\n\nimpl Flag {\n    /// Look at the signal.\n    pub fn check(&mut self) { self.signal.reload(); }\n    /// Set it.\n    pub fn raise(&mut self) { self.signal.up(); }\n    /// Unset it.\n    pub fn lower(&mut self) { self.signal.down(); }\n}\n",
    );
    write(
        r,
        "crates/panel/src/owner.rs",
        "//! The owner of a store.\n\nuse data::store::Store;\n\nmod parts;\n\n/// Owns a store.\npub struct Owner { store: Store }\n\nimpl Owner {\n    /// Read again.\n    pub fn refresh(&mut self) { self.store.reload(); }\n    /// Clear.\n    pub fn clear_all(&mut self) { self.store.forget(); }\n    /// Both.\n    pub fn restart(&mut self) { self.settle_down(); }\n}\n",
    );
    write(
        r,
        "crates/panel/src/owner/parts.rs",
        "//! More of the owner.\n\nuse super::Owner;\n\nimpl Owner {\n    /// Settle.\n    pub fn settle_down(&mut self) {}\n}\n",
    );
    dir
}

/// The part of a note under `heading`.
fn section<'a>(note: &'a str, heading: &str) -> &'a str {
    let from = note
        .find(&format!("## {heading}\n"))
        .unwrap_or_else(|| panic!("no {heading}: {note}"));
    let rest = &note[from + 3..];
    &rest[..rest.find("\n## ").unwrap_or(rest.len())]
}

/// A call on a receiver of unknown type is matched to the only method of its
/// name. That alone makes no user: the caller's file must name something of
/// the method's file as well.
#[test]
fn an_equal_method_name_alone_makes_no_user() {
    let dir = stores();
    run(dir.path());
    let vault = dir.path().join("obsidian");

    let store = read(&vault, "01-Core/data/Store.md");
    let used_by = section(&store, "Used by");
    assert!(used_by.contains("[[Owner]]"), "{used_by}");
    assert!(used_by.contains("`refresh`"), "{used_by}");
    assert!(!used_by.contains("Flag"), "{used_by}");
    let flag = read(&vault, "01-Core/panel/Flag.md");
    assert!(!flag.contains("[[Store]]"), "{flag}");

    // The index keeps the match, with the confidence it has.
    let facts = scan_repo(dir.path()).unwrap();
    assert!(facts.edges.iter().any(|e| {
        e.src == "panel::flag::Flag::check"
            && e.dst == "data::store::Store::reload"
            && e.confidence == cl_core::Confidence::Low
    }));
}

/// The tests of a crate are in its own note, so a type they alone use would
/// have its own crate among the code that uses it.
#[test]
fn a_test_is_no_user_of_the_code_it_tests() {
    let dir = stores();
    let r = dir.path();
    write(
        r,
        "crates/data/tests/rows.rs",
        "use data::store::Store;\n\n#[test]\nfn forgets_its_rows() {\n    let mut store: Store = todo!();\n    store.forget();\n}\n",
    );
    let owner = read(r, "crates/panel/src/owner.rs");
    write(
        r,
        "crates/panel/src/owner.rs",
        &(owner
            + "\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn reads_its_rows() {\n        let store: Store = todo!();\n        store.rows();\n    }\n}\n"),
    );
    run(r);
    let vault = r.join("obsidian");
    let store = read(&vault, "01-Core/data/Store.md");
    let used_by = section(&store, "Used by");
    assert!(used_by.contains("[[Owner]]"), "{used_by}");
    for test in ["forgets_its_rows", "reads_its_rows", "[[data]]"] {
        assert!(!used_by.contains(test), "{used_by}");
    }
    assert!(section(&store, "Tested by").contains("crates/data/tests/rows.rs"));
}

/// The first sentences of the wiki name only what there is.
#[test]
fn the_home_note_counts_source_files_and_names_no_flow_that_is_not_there() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[package]\nname = \"small\"\n");
    write(
        r,
        "src/lib.rs",
        "//! A small library.\npub mod sums;\npub mod words;\n",
    );
    write(
        r,
        "src/sums.rs",
        "//! Sums.\npub fn add(a: u8) -> u8 { a }\n",
    );
    write(
        r,
        "src/words.rs",
        "//! Words.\npub fn cut(a: u8) -> u8 { a }\n",
    );
    write(
        r,
        ".github/workflows/ci.yml",
        "name: CI\non: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test\n",
    );
    run(r);
    let home = read(&r.join("obsidian"), "_HOME.md");
    assert!(
        home.contains("a Rust codebase of 1 crate and 3 source files."),
        "{home}"
    );
    assert!(home.contains("**Start with the crates**"), "{home}");
    assert!(!home.contains("how it fits together"), "{home}");

    let with_flows = stores();
    run(with_flows.path());
    let home = read(&with_flows.path().join("obsidian"), "_HOME.md");
    assert!(
        home.contains("**Start with how it fits together**"),
        "{home}"
    );
}

/// The home note is where a newcomer starts: it lists how the product starts,
/// and not the tools its maintainers keep among the packages.
#[test]
fn the_home_note_leaves_out_the_tools() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(r, "crates/data/Cargo.toml", "[package]\nname = \"data\"\n");
    write(
        r,
        "crates/data/src/lib.rs",
        "//! Data.\npub mod rows;\npub mod sums;\n",
    );
    write(
        r,
        "crates/data/src/rows.rs",
        "//! Rows.\n\n/// Load the rows.\npub fn load() -> u8 { 1 }\n",
    );
    write(
        r,
        "crates/data/src/sums.rs",
        "//! Sums.\n\n/// Add one.\npub fn add(a: u8) -> u8 { a + 1 }\n",
    );
    for (name, toolkit) in [("shop_app", "gpui = \"1\"\n"), ("theme_importer", "")] {
        write(
            r,
            &format!("crates/{name}/Cargo.toml"),
            &format!(
                "[package]\nname = \"{name}\"\n[dependencies]\n{toolkit}data = {{ path = \"../data\" }}\n"
            ),
        );
        write(
            r,
            &format!("crates/{name}/src/main.rs"),
            "fn main() {\n    let rows = data::rows::load();\n    let _ = data::sums::add(rows);\n}\n",
        );
    }
    run(r);
    let vault = r.join("obsidian");
    let home = read(&vault, "_HOME.md");
    assert!(home.contains("[[shop_app Startup Flow]]"), "{home}");
    assert!(!home.contains("theme_importer"), "{home}");
    assert!(home.contains("[[01-Core/shop_app/_index|"), "{home}");
    // The overviews of the folders still have them all, and it says so.
    assert!(
        home.contains("[[01-Core/_index|All of the code]]"),
        "{home}"
    );
    let code = read(&vault, "01-Core/_index.md");
    assert!(code.contains("theme_importer"), "{code}");
    let all = read(&vault, "00-Architecture/_index.md");
    assert!(all.contains("[[theme_importer Startup Flow]]"), "{all}");
    let notes = cl_wiki::query::list_notes(r).unwrap();
    let behind: Vec<&str> = notes
        .iter()
        .filter(|n| n.backstage)
        .map(|n| n.title.as_str())
        .collect();
    assert!(
        behind.contains(&"theme_importer Startup Flow"),
        "{behind:?}"
    );
    assert!(behind.contains(&"theme_importer"), "{behind:?}");
    assert!(!behind.contains(&"shop_app"), "{behind:?}");
    // One sync settles it.
    assert!(run(r).written.is_empty());
}

/// A note its owner wrote may have the name of a crate. Its folder need not
/// have a map, and every note CodeLore writes links the map of its folder:
/// taken for the note of the crate, such a note failed the linter, and with it
/// every sync. The crate's note gets a name of its own instead, in its own
/// folder, and the owner's stays as it is.
#[test]
fn a_hand_note_with_the_name_of_a_crate_never_stops_a_sync() {
    for hand in ["06-Notes/engine.md", "engine.md"] {
        let dir = fixture();
        let root = dir.path();
        let vault = root.join("obsidian");
        let own = "# engine\n\nMy notes on steam engines.\n";
        write(&vault, hand, own);

        let report = run(root);
        assert_eq!(read(&vault, hand), own);
        assert_eq!(entry_of(root, hand).origin, Origin::Adopted);
        let note = "01-Core/engine/engine (engine).md";
        assert_eq!(entry_of(root, note).id, "crate:engine", "{hand}");
        assert!(read(&vault, note).contains("# engine (engine)\n"));
        assert_eq!(report.link_rate, 1.0, "{hand}: {report:?}");
        assert!(run(root).written.is_empty(), "{hand}");
    }
}

/// In a folder with a map the note of its owner still stands for the crate.
#[test]
fn a_hand_note_beside_a_map_stands_for_the_crate_of_its_name() {
    let dir = fixture();
    let root = dir.path();
    let vault = root.join("obsidian");
    write(&vault, "06-Notes/_index.md", "# Notes\n\n- [[engine]]\n");
    write(
        &vault,
        "06-Notes/engine.md",
        "# engine\n\nHow matching works.\n",
    );
    run(root);
    assert_eq!(entry_of(root, "06-Notes/engine.md").id, "crate:engine");
    assert!(!vault.join("01-Core/engine/engine.md").exists());
}
