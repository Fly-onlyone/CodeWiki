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
    assert!(!home.contains("architecture flows"), "{home}");

    let with_flows = stores();
    run(with_flows.path());
    let home = read(&with_flows.path().join("obsidian"), "_HOME.md");
    assert!(
        home.contains("**Start with the architecture flows**"),
        "{home}"
    );
}
