use super::*;

#[test]
fn a_submission_is_woven_into_the_note_and_recorded() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    let before = read(&vault, PRICE);
    let waiting = explanations::waiting_counts(root).unwrap();

    let outcome = explain_price(root);
    assert_eq!(
        outcome,
        Outcome::Saved {
            path: PRICE.into(),
            sections: vec!["How it works".into(), "Gotchas".into()],
            pictures: 2,
            waiting: Counts {
                behind: 0,
                unexplained: waiting.unexplained - 1,
                incomplete: 0
            },
            behind: Vec::new(),
            kept: Vec::new(),
            message: None,
        }
    );
    let note = read(&vault, PRICE);
    assert!(note.contains(&format!("## How it works\n\n{WORKS}\n")));
    assert!(note.contains(&format!("## Gotchas\n\n{GOTCHA}\n\n## See also")));
    // Every fact is as rules wrote it.
    let (head, sections) = cl_vault::note::split(&note);
    let (old_head, old_sections) = cl_vault::note::split(&before);
    assert_eq!(head, old_head);
    for old in old_sections.iter().filter(|s| s.heading != "How it works") {
        assert!(sections.contains(old), "{}", old.heading);
    }
    // The pictures stand in the order of the note's sections.
    assert_eq!(
        read(&vault, PRICE_PICTURES),
        format!("# section: How it works\n{FLOW_PICTURE}\n# section: Gotchas\n{CALLOUT}")
    );

    let saved = entry(root, PRICE);
    assert_eq!(saved.model.as_deref(), Some("test-agent"));
    assert_eq!(saved.illustration.as_deref(), Some(PRICE_PICTURES));
    assert_eq!(saved.body_hash, cl_vault::body_hash(&note));
    let explained = saved.explained.clone().unwrap();
    assert_eq!(explained.sections, ["How it works", "Gotchas"]);
    assert_eq!(explained.sources, saved.sources);
    assert!(saved.behind.is_empty());

    // To a reader of the vault the note is explained, and has its pictures.
    let content = cl_wiki::query::read_note(root, PRICE).unwrap();
    assert_eq!(
        content.info.explanation,
        cl_wiki::query::Explanation::Explained
    );
    assert_eq!(content.info.explained_by.as_deref(), Some("test-agent"));
    assert_eq!(content.pictures.len(), 2);
    assert_eq!(content.pictures[0].section, "How it works");
    let waits = cl_wiki::query::read_note(root, BOOK).unwrap();
    assert_eq!(waits.info.explanation, cl_wiki::query::Explanation::Waiting);
    assert!(waits.pictures.is_empty());

    // The brief shows the agent its own text.
    let brief = explanations::brief(root, PRICE).unwrap();
    let by: Vec<&str> = brief.yours.iter().map(|y| y.written_by.as_str()).collect();
    assert_eq!(&by[1..], ["agent", "agent"]);
    assert_eq!(brief.yours[1].text, WORKS);
    assert_eq!(brief.explained_by.as_deref(), Some("test-agent"));
    assert_eq!(brief.pictures.len(), 2);

    // A sync leaves it alone: it is no note a person edited, and it no
    // longer waits.
    let report = sync(root);
    assert!(
        report.written.is_empty() && report.proposed.is_empty(),
        "{report:?}"
    );
    assert!(
        report.merged.is_empty() && report.behind.is_empty(),
        "{report:?}"
    );
    assert_eq!(read(&vault, PRICE), note);
    let queue = explanations::queue(
        root,
        &Scope {
            limit: Some(20),
            ..Scope::default()
        },
    )
    .unwrap();
    assert!(!queue.notes.iter().any(|n| n.path == PRICE));
}

/// When the record of a submission cannot be saved, the note goes back to
/// what it was: a note whose file changed and whose record did not would
/// look edited by hand, and no agent could write it again.
#[test]
fn a_submission_whose_record_cannot_be_saved_leaves_the_note_as_it_was() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    let before = read(&vault, PRICE);
    let meta_before = VaultMeta::load(&vault).unwrap();
    let mut sent = submission(root, PRICE, &[("How it works", WORKS), ("Gotchas", GOTCHA)]);
    sent.pictures = vec![picture("Gotchas", CALLOUT)];

    // A folder where the registry goes: the save of the record fails.
    let registry = vault.join(".codelore/registry.json");
    fs::remove_file(&registry).unwrap();
    fs::create_dir(&registry).unwrap();
    assert!(explanations::submit(root, PRICE, &sent).is_err());

    assert_eq!(read(&vault, PRICE), before);
    assert!(!vault.join(PRICE_PICTURES).exists());
    fs::remove_dir(&registry).unwrap();
    let meta_after = VaultMeta::load(&vault).unwrap();
    assert_eq!(meta_after.notes, meta_before.notes);
    assert_eq!(entry(root, PRICE).body_hash, cl_vault::body_hash(&before));

    // The same submission goes through once the record can be saved.
    assert!(matches!(submit(root, PRICE, &sent), Outcome::Saved { .. }));
}

#[test]
fn a_note_that_is_behind_comes_first_and_is_cleared_by_writing_again() {
    let dir = repo();
    let root = dir.path();
    let mut sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    // The agent read a second file to write this.
    sent.read = vec![
        "crates\\engine\\src\\book.rs".into(),
        "crates/engine/src/pricing.rs".into(),
        "no/such/file.rs".into(),
        "../outside.rs".into(),
    ];
    assert!(matches!(submit(root, PRICE, &sent), Outcome::Saved { .. }));
    let from: Vec<String> = entry(root, PRICE)
        .explained
        .unwrap()
        .sources
        .into_iter()
        .map(|s| s.path)
        .collect();
    assert_eq!(
        from,
        ["crates/engine/src/pricing.rs", "crates/engine/src/book.rs"]
    );

    // That file changes. The note's own facts do not.
    let book = read(root, "crates/engine/src/book.rs")
        .replace("self.best = price;", "self.best = price; let _ = 0;");
    write(root, "crates/engine/src/book.rs", &book);
    let report = sync(root);
    assert_eq!(report.behind, [PRICE], "{report:?}");
    assert_eq!(
        cl_wiki::query::read_note(root, PRICE)
            .unwrap()
            .info
            .explanation,
        cl_wiki::query::Explanation::Behind
    );

    let queue = explanations::queue(root, &Scope::default()).unwrap();
    assert_eq!(queue.waiting.behind, 1);
    assert_eq!(queue.notes[0].path, PRICE);
    assert_eq!(queue.notes[0].why, Why::Behind);
    assert_eq!(queue.notes[0].behind, ["crates/engine/src/book.rs changed"]);
    // It is found by the file that changed, though the note is not about it.
    let by_file = explanations::queue(
        root,
        &Scope {
            files: vec!["crates/engine/src/book.rs".into()],
            limit: Some(20),
            ..Scope::default()
        },
    )
    .unwrap();
    assert!(by_file.notes.iter().any(|n| n.path == PRICE));

    let brief = explanations::brief(root, PRICE).unwrap();
    assert_eq!(brief.behind, ["crates/engine/src/book.rs changed"]);
    let changed: Vec<(&str, bool)> = brief
        .sources
        .iter()
        .map(|s| (s.path.as_str(), s.changed))
        .collect();
    assert_eq!(
        changed,
        [
            ("crates/engine/src/pricing.rs", false),
            ("crates/engine/src/book.rs", true)
        ]
    );
    assert!(!brief.sync_first);

    // The agent reads the files again and writes: the note is up to date.
    let mut again = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    again.read = vec!["crates/engine/src/book.rs".into()];
    assert!(matches!(submit(root, PRICE, &again), Outcome::Saved { .. }));
    assert!(entry(root, PRICE).behind.is_empty());
    assert_eq!(explanations::waiting_counts(root).unwrap().behind, 0);
    assert!(sync(root).behind.is_empty());
}

#[test]
fn a_sync_counts_as_waiting_only_what_the_queue_lists() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    let mut sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    sent.read = vec!["crates/engine/src/book.rs".into()];
    assert!(matches!(submit(root, PRICE, &sent), Outcome::Saved { .. }));

    // Its owner adds a line to the explained note. Then a file the agent
    // read changes; the note's own facts do not.
    let note = read(&vault, PRICE);
    write(&vault, PRICE, &format!("{note}\nA line its owner wrote.\n"));
    let book = read(root, "crates/engine/src/book.rs")
        .replace("self.best = price;", "self.best = price; let _ = 0;");
    write(root, "crates/engine/src/book.rs", &book);
    let report = sync(root);

    // The explanation may be behind, and the note keeps the reason.
    assert_eq!(report.behind_edited, [PRICE], "{report:?}");
    assert_eq!(
        entry(root, PRICE).behind,
        ["crates/engine/src/book.rs changed"]
    );
    // No agent rewrites a note its owner changed. It is in no queue, so the
    // sync does not say that it waits: an agent told of a waiting note would
    // look for it and find none.
    assert!(report.behind.is_empty(), "{report:?}");
    assert_eq!(
        explanations::waiting_counts(root).unwrap(),
        Counts {
            behind: report.behind.len(),
            unexplained: report.unexplained,
            incomplete: report.incomplete
        }
    );
    let queue = explanations::queue(
        root,
        &Scope {
            limit: Some(20),
            ..Scope::default()
        },
    )
    .unwrap();
    assert!(!queue.notes.iter().any(|n| n.path == PRICE), "{queue:?}");
}

#[test]
fn a_submission_with_faults_writes_nothing_and_names_each() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    let note = read(&vault, PRICE);
    let recorded = entry(root, PRICE);
    let long = "word ".repeat(MAX_SECTION_WORDS + 1);
    let mut sent = submission(
        root,
        PRICE,
        &[
            ("Items", "- `Price` is mine now."),
            (
                "Gotchas",
                "See [[No Such Note]] and [the docs](https://example.com).",
            ),
            ("Gotchas", "Twice."),
            ("How it works", "Before.\n\n## Source\n\nA new place."),
            ("What it does", &long),
        ],
    );
    sent.pictures = vec![
        picture("Items", CALLOUT),
        picture(
            "Gotchas",
            "root = Picture([c])\nc = Stat(\"Ticks\", \"64\")\n",
        ),
        picture("Gotchas", CALLOUT),
    ];
    let found = issues(submit(root, PRICE, &sent));
    for expected in [
        "`Items` is not a section an agent writes in this kind of note; yours are: What it does, How it works, Gotchas",
        "`Gotchas` was sent twice",
        "`How it works`: a section's text holds no `#` or `##` heading",
        "`What it does`: 301 words; at most 300",
        "[link-unresolved] link `[[No Such Note]]` does not resolve",
        "[wikilinks-only] use `[[wikilinks]]`, not Markdown links",
        "a picture names the section `Items`",
        "picture for `Gotchas`: unknown-component",
        "two pictures for `Gotchas`",
    ] {
        assert!(
            found.iter().any(|issue| issue.contains(expected)),
            "missing `{expected}` in {found:#?}"
        );
    }
    assert_eq!(read(&vault, PRICE), note);
    assert_eq!(entry(root, PRICE), recorded);
    assert!(!vault.join(PRICE_PICTURES).exists());

    // Nothing sent, an empty text, and a code block where the blocks are
    // the rules'.
    let found = issues(submit(root, PRICE, &submission(root, PRICE, &[])));
    assert!(found[0].starts_with("no section was sent"), "{found:?}");
    let found = issues(submit(
        root,
        PRICE,
        &submission(root, PRICE, &[("Gotchas", "  ")]),
    ));
    assert!(found[0].contains("the text is empty"), "{found:?}");
    let flow = read(&vault, FLOW);
    let found = issues(submit(
        root,
        FLOW,
        &submission(
            root,
            FLOW,
            &[(
                "How it works",
                "My own.\n\n```mermaid\nflowchart LR\n  a --> b\n```",
            )],
        ),
    ));
    assert!(
        found.iter().any(|i| i.contains("send prose only")),
        "{found:?}"
    );
    assert_eq!(read(&vault, FLOW), flow);

    // Five pictures are one too many, and a picture needs its section.
    let mut sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    sent.pictures = vec![
        picture("How it works", CALLOUT),
        picture("What it does", CALLOUT),
    ];
    let found = issues(submit(root, PRICE, &sent));
    let missing: Vec<&String> = found
        .iter()
        .filter(|i| i.contains("a picture names"))
        .collect();
    let (_, sections) = cl_vault::note::split(&note);
    let lacking = ["How it works", "What it does"]
        .iter()
        .filter(|h| !sections.iter().any(|s| s.heading == **h))
        .count();
    assert_eq!(missing.len(), lacking, "{found:?}");
}

const CI_NOTE: &str = "05-Operations/CI Workflow (ci.yml).md";

const GUIDE_NOTE: &str = "05-Operations/From Push to Release.md";

/// `repo()` with a workflow file, synced.
fn repo_with_ci() -> tempfile::TempDir {
    let dir = repo();
    write(
        dir.path(),
        ".github/workflows/ci.yml",
        "name: CI\non: push\njobs:\n  test:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test -p engine\n",
    );
    sync(dir.path());
    dir
}

#[test]
fn a_command_block_in_run_it_locally_of_a_workflow_note_is_accepted() {
    let dir = repo_with_ci();
    let root = dir.path();
    let text = "Run the same tests on your machine:\n\n```sh\ncargo test -p engine\n```";
    let outcome = submit(
        root,
        CI_NOTE,
        &submission(root, CI_NOTE, &[("Run it locally", text)]),
    );
    assert!(matches!(outcome, Outcome::Saved { .. }), "{outcome:?}");
    let vault = root.join("obsidian");
    let note = read(&vault, CI_NOTE);
    assert!(
        note.contains(&format!("## Run it locally\n\n{text}\n")),
        "{note}"
    );
    let meta = VaultMeta::load(&vault).unwrap();
    let found: Vec<_> = cl_vault::lint(
        &note,
        CI_NOTE,
        NoteKind::Workflow,
        &meta.registry().unwrap(),
        cl_vault::Mode::Strict,
    )
    .into_iter()
    .filter(|i| i.severity == cl_vault::Severity::Error)
    .collect();
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_code_block_in_how_it_works_of_the_guide_from_push_to_release_is_refused() {
    let dir = repo_with_ci();
    let root = dir.path();
    let vault = root.join("obsidian");
    let before = read(&vault, GUIDE_NOTE);
    let found = issues(submit(
        root,
        GUIDE_NOTE,
        &submission(
            root,
            GUIDE_NOTE,
            &[(
                "How it works",
                "My own.\n\n```mermaid\nflowchart LR\n  a --> b\n```",
            )],
        ),
    ));
    assert!(
        found.iter().any(|i| i.contains("send prose only")),
        "{found:?}"
    );
    assert_eq!(read(&vault, GUIDE_NOTE), before);
}

#[test]
fn a_submission_against_an_older_note_or_older_facts_is_turned_back() {
    let dir = repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    let note = read(&vault, PRICE);

    let mut old = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    old.base = "the hash of an older note".into();
    match submit(root, PRICE, &old) {
        Outcome::Changed { message } => {
            assert!(message.contains("read the brief again"), "{message}")
        }
        other => panic!("{other:?}"),
    }

    // The code changes and nobody syncs: the facts of the note are old.
    let sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    let pricing = read(root, "crates/engine/src/pricing.rs")
        .replace("integer ticks", "integer ticks of one cent");
    write(root, "crates/engine/src/pricing.rs", &pricing);
    assert!(explanations::brief(root, PRICE).unwrap().sync_first);
    match submit(root, PRICE, &sent) {
        Outcome::SyncFirst { message } => {
            assert!(
                message.contains("crates/engine/src/pricing.rs"),
                "{message}"
            )
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(read(&vault, PRICE), note);
    assert_eq!(entry(root, PRICE).explained, None);

    // After the sync the older submission is against an older note.
    sync(root);
    assert!(matches!(
        submit(root, PRICE, &sent),
        Outcome::Changed { .. }
    ));
    let fresh = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    assert!(matches!(submit(root, PRICE, &fresh), Outcome::Saved { .. }));
    assert!(read(&vault, PRICE).contains("of one cent"));

    // A note whose file is gone waits for a sync.
    fs::remove_file(vault.join(BOOK)).unwrap();
    let gone = Submission {
        base: "any".into(),
        sections: vec![written("Gotchas", GOTCHA)],
        ..Submission::default()
    };
    assert!(matches!(
        submit(root, BOOK, &gone),
        Outcome::SyncFirst { .. }
    ));
}

#[test]
fn a_sync_that_changes_no_fact_still_lets_the_note_be_written() {
    let dir = repo();
    let root = dir.path();
    // A function's body: no fact of the note changes.
    let pricing =
        read(root, "crates/engine/src/pricing.rs").replace("{ Price(0) }", "{ Price(0u64) }");
    write(root, "crates/engine/src/pricing.rs", &pricing);
    assert!(explanations::brief(root, PRICE).unwrap().sync_first);

    let report = sync(root);
    assert!(
        report.written.is_empty() && report.merged.is_empty(),
        "{report:?}"
    );
    // The sync read the file as it is now, so the brief does not stop.
    assert!(!explanations::brief(root, PRICE).unwrap().sync_first);
    let sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    assert!(matches!(submit(root, PRICE, &sent), Outcome::Saved { .. }));
}
