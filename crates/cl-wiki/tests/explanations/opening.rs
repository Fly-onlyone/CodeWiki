//! The sentence under a note's title: the explanation's first, where the
//! code has none of its author's.

use super::*;

const CLI: &str = "01-Core/cli/cli.md";
const RULE: &str = "> Rust crate `cli` with 0 top-level modules.\n";
const PLAIN: &str = "> The command a trader types to try the [[x]].\n";
const WHAT: &str = "The command a trader types to try the [[engine]]. It places one order.";

fn explain_cli(root: &Path, what: &str) {
    let sent = submission(root, CLI, &[("What it does", what)]);
    assert!(matches!(submit(root, CLI, &sent), Outcome::Saved { .. }));
}

/// The sentence of `PLAIN`, which names the crate as a word and not a link.
fn plain() -> String {
    PLAIN.replace("[[x]]", "engine")
}

/// Every file of the vault, by its path, but the records of the run.
fn notes(root: &Path) -> std::collections::BTreeMap<String, String> {
    VaultMeta::load(&root.join("obsidian"))
        .unwrap()
        .notes
        .values()
        .map(|e| (e.path.clone(), read(&root.join("obsidian"), &e.path)))
        .collect()
}

/// Write `text` as the note about `cli` and record it as CodeLore's own.
fn put(root: &Path, text: &str) {
    let vault = root.join("obsidian");
    write(&vault, CLI, text);
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(CLI).unwrap().id.clone();
    meta.notes.get_mut(&id).unwrap().body_hash = cl_vault::body_hash(text);
    meta.save(&vault).unwrap();
}

#[test]
fn an_explanation_gives_a_note_its_sentence_and_changes_no_other_line() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    assert!(read(&vault, CLI).contains(RULE));
    let before = notes(root);
    explain_cli(root, WHAT);
    let note = read(&vault, CLI);
    assert!(note.contains(&plain()), "{note}");
    assert!(note.contains("the [[engine]]. It places"), "{note}");
    for (path, text) in notes(root) {
        assert!(path == CLI || text == before[&path], "{path}");
    }
    // The next sync has nothing to do.
    let report = sync(root);
    assert!(report.merged.is_empty() && report.written.is_empty());
    assert_eq!(read(&vault, CLI), note);

    // Explained anew, the sentence is the new one.
    explain_cli(root, "Tries the engine from a terminal.");
    assert!(read(&vault, CLI).contains("\n> Tries the engine from a terminal.\n"));

    // A note whose author wrote a sentence keeps it.
    let sent = submission(root, PRICE, &[("What it does", "Counts ticks.")]);
    submit(root, PRICE, &sent);
    assert!(read(&vault, PRICE).contains("\n> A price in integer ticks.\n"));
}

#[test]
fn a_vault_explained_before_gets_its_sentences_at_the_next_sync() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    explain_cli(root, WHAT);
    let led = read(&vault, CLI);
    // As an older version left it.
    let old = led.replace(&plain(), RULE);
    put(root, &old);
    let others = notes(root);
    let report = sync(root);
    assert_eq!(report.merged, [CLI]);
    assert_eq!(read(&vault, CLI), led);
    for (path, text) in notes(root) {
        assert!(path == CLI || text == others[&path], "{path}");
    }
    assert_eq!(entry(root, CLI).body_hash, cl_vault::body_hash(&led));
    assert!(sync(root).merged.is_empty());

    // New facts keep the sentence.
    let main = read(root, "crates/cli/src/main.rs");
    write(
        root,
        "crates/cli/src/main.rs",
        &format!("{main}\npub fn again() {{ main() }}\n"),
    );
    let report = sync(root);
    assert!(report.merged.contains(&CLI.to_string()), "{report:?}");
    assert!(read(&vault, CLI).contains(&plain()));
}

#[test]
fn a_note_its_owner_changed_keeps_its_sentence() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    explain_cli(root, WHAT);
    let mine = read(&vault, CLI).replace(&plain(), RULE) + "\nMine.\n";
    write(&vault, CLI, &mine);
    let report = sync(root);
    assert_eq!(read(&vault, CLI), mine);
    assert!(report.proposed.is_empty(), "{report:?}");
    assert!(proposal::list(&vault).unwrap().is_empty());
}

/// The sentence is never one that the explanation no longer has, and never
/// stands where the author wrote one.
#[test]
fn a_sync_puts_a_sentence_right_that_a_new_explanation_left_wrong() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    explain_cli(root, WHAT);
    // What opens with a list gives no sentence.
    explain_cli(root, "- Places an order.\n- Prints it.");
    sync(root);
    assert!(read(&vault, CLI).contains(RULE));
    explain_cli(root, "Tries the engine.");
    assert!(read(&vault, CLI).contains("\n> Tries the engine.\n"));

    // An explanation that began with the author's own sentence.
    for what in ["A price in integer ticks. It is exact.", "Counts ticks."] {
        let sent = submission(root, PRICE, &[("What it does", what)]);
        submit(root, PRICE, &sent);
    }
    sync(root);
    assert!(read(&vault, PRICE).contains("\n> A price in integer ticks.\n"));
    assert!(sync(root).merged.is_empty());
}

#[test]
fn a_proposal_does_not_take_a_good_sentence_from_its_owner() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    explain_cli(root, WHAT);
    // The explanation is the owner's now, and the title line stays.
    let mine = read(&vault, CLI).replace(
        "The command a trader types to try the [[engine]].",
        "My words.",
    );
    assert!(mine.contains(&plain()) && mine.contains("My words."));
    write(&vault, CLI, &mine);
    let main = read(root, "crates/cli/src/main.rs");
    write(
        root,
        "crates/cli/src/main.rs",
        &format!("{main}\npub fn again() {{ main() }}\n"),
    );
    sync(root);
    let proposals = proposal::list(&vault).unwrap();
    assert_eq!(proposals.len(), 1);
    let proposed = proposal::proposed_text(&vault, &proposals[0].id).unwrap();
    assert!(proposed.contains(&plain()), "{proposed}");
}

/// The sentences rules write for want of a better one give way. This holds
/// the list in `opening.rs` to what the rules really write.
#[test]
fn each_sentence_that_says_only_the_kind_gives_way_to_an_explanation() {
    let dir = repo();
    let root = dir.path();
    write(
        root,
        "crates/engine/src/lib.rs",
        "pub mod book;\npub mod bare;\npub mod pricing;\n",
    );
    write(
        root,
        "crates/engine/src/bare.rs",
        "pub struct Worker { pub n: u8 }\nimpl Worker {\n    pub fn run(&self) -> u8 { self.n }\n    pub fn stop(&self) -> u8 { self.run() }\n    pub fn rest(&self) -> u8 { self.stop() }\n}\n",
    );
    write(root, "tool/__init__.py", "");
    write(root, "tool/one.py", "def one():\n    return 1\n");
    write(
        root,
        "tool/two.py",
        "from tool.one import one\n\ndef two():\n    return one() + one()\n",
    );
    for n in 0..6 {
        write(
            root,
            &format!("site/page{n}.php"),
            "<?php\nfunction a() {}\n",
        );
    }
    sync(root);
    let vault = root.join("obsidian");
    let sentence = |note: &str| {
        cl_vault::Note::parse(&read(&vault, note))
            .summary
            .unwrap_or_default()
    };
    let mut kinds = std::collections::BTreeSet::new();
    for path in notes(root).into_keys() {
        let said = sentence(&path);
        let kind = [
            ("crate", "top-level modules."),
            ("package", "` with 2 modules."),
            ("module", " defining "),
            ("type with methods", " methods."),
            ("files", "mapped at file level."),
        ]
        .into_iter()
        .filter(|(_, mark)| said.contains(mark))
        .map(|(kind, _)| kind)
        .next_back();
        let Some(kind) = kind.filter(|_| entry(root, &path).kind == NoteKind::Concept) else {
            continue;
        };
        kinds.insert(kind);
        let sent = submission(root, &path, &[("What it does", "It helps the trader.")]);
        submit(root, &path, &sent);
        assert_eq!(sentence(&path), "It helps the trader.", "{path}: {said}");
    }
    assert_eq!(
        kinds.into_iter().collect::<Vec<_>>(),
        ["crate", "files", "module", "package", "type with methods"]
    );
}
