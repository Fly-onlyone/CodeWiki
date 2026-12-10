use super::*;

const TESTS: &str = "What the tests protect";

const DOES: &str = "A price is a whole number of ticks.";

const PROTECTS: &str = "The tests pin the zero price, which every empty book starts from.";

/// A file no note is about, so that only an agent that says it read it
/// is written from it.
const NOTES: &str = "docs/notes.txt";

/// [`repo`] with a test file that reaches `Price`, synced again.
fn tested_repo() -> tempfile::TempDir {
    let dir = repo();
    let r = dir.path();
    write(
        r,
        "crates/engine/tests/pricing.rs",
        "use engine::pricing::Price;\n\n#[test]\nfn zero() {\n    let _ = Price::zero();\n}\n",
    );
    write(r, NOTES, "Notes on the engine.\n");
    sync(r);
    assert!(entry(r, PRICE).tested);
    dir
}

/// Explain `Price` in every section of the agent's but the one about its
/// tests.
fn explain_price_but_its_tests(root: &Path) -> Outcome {
    let sent = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            ("Gotchas", GOTCHA),
        ],
    );
    submit(root, PRICE, &sent)
}

fn every_why(root: &Path) -> Vec<(String, Why)> {
    explanations::every(root, &[])
        .unwrap()
        .notes
        .into_iter()
        .map(|n| (n.path, n.why))
        .collect()
}

#[test]
fn an_explained_tested_note_without_the_section_about_its_tests_waits_as_incomplete() {
    let dir = tested_repo();
    let root = dir.path();
    let before = explanations::waiting_counts(root).unwrap();
    assert_eq!(before.incomplete, 0);

    let outcome = explain_price_but_its_tests(root);
    assert_eq!(
        outcome,
        Outcome::Saved {
            path: PRICE.into(),
            sections: vec![
                "What it does".into(),
                "How it works".into(),
                "Gotchas".into()
            ],
            pictures: 0,
            waiting: Counts {
                behind: 0,
                unexplained: before.unexplained - 1,
                incomplete: 1,
            },
            behind: Vec::new(),
            kept: Vec::new(),
            message: None,
        }
    );
    let waiting = every_why(root);
    assert_eq!(
        waiting.last(),
        Some(&(PRICE.to_string(), Why::Incomplete)),
        "{waiting:?}"
    );
    assert_eq!(
        waiting
            .iter()
            .filter(|(_, why)| *why == Why::Incomplete)
            .count(),
        1
    );
    // A sync counts it the same way, and the queue says so in its JSON.
    let report = sync(root);
    assert_eq!(report.incomplete, 1, "{report:?}");
    let queue = serde_json::to_value(explanations::every(root, &[]).unwrap()).unwrap();
    assert_eq!(queue["waiting"]["incomplete"], 1, "{queue}");
    let price = queue["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["path"] == PRICE)
        .unwrap();
    assert_eq!(price["why"], "incomplete");

    // The same note when no test reaches it: it does not wait.
    let vault = root.join("obsidian");
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(PRICE).unwrap().id.clone();
    meta.notes.get_mut(&id).unwrap().tested = false;
    meta.save(&vault).unwrap();
    assert_eq!(explanations::waiting_counts(root).unwrap().incomplete, 0);
    assert!(!every_why(root).iter().any(|(path, _)| path == PRICE));
}

#[test]
fn no_count_of_incomplete_notes_is_written_when_there_is_none() {
    let dir = repo();
    let root = dir.path();
    let counts = serde_json::to_value(explanations::waiting_counts(root).unwrap()).unwrap();
    assert!(counts.get("incomplete").is_none(), "{counts}");
    let report = serde_json::to_value(sync(root)).unwrap();
    assert!(report.get("incomplete").is_none(), "{report}");
}

#[test]
fn a_hand_edited_incomplete_note_does_not_wait() {
    let dir = tested_repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    assert!(matches!(
        explain_price_but_its_tests(root),
        Outcome::Saved { .. }
    ));
    assert_eq!(explanations::waiting_counts(root).unwrap().incomplete, 1);
    let note = read(&vault, PRICE);
    write(&vault, PRICE, &format!("{note}\nA line its owner wrote.\n"));
    assert_eq!(explanations::waiting_counts(root).unwrap().incomplete, 0);
    assert!(!every_why(root).iter().any(|(path, _)| path == PRICE));
}

#[test]
fn behind_comes_first_then_never_explained_then_incomplete() {
    const FIRST: &str = "Plain words about this note.";
    let dir = tested_repo();
    let root = dir.path();
    // Every note is explained in full, but one that stays unexplained, one
    // that lacks the section about its tests, and one written from a file
    // that changes next.
    for note in explanations::every(root, &[]).unwrap().notes {
        if [BOOK, PRICE, FLOW].contains(&note.path.as_str()) {
            continue;
        }
        let brief = explanations::brief(root, &note.path).unwrap();
        let sections: Vec<(&str, &str)> = brief
            .yours
            .iter()
            .map(|y| (y.heading.as_str(), FIRST))
            .collect();
        let outcome = submit(root, &note.path, &submission(root, &note.path, &sections));
        assert!(matches!(outcome, Outcome::Saved { .. }), "{outcome:?}");
    }
    assert!(matches!(
        explain_price_but_its_tests(root),
        Outcome::Saved { .. }
    ));
    let mut sent = submission(root, FLOW, &[("How it works", FIRST)]);
    sent.read = vec![NOTES.into()];
    assert!(matches!(submit(root, FLOW, &sent), Outcome::Saved { .. }));
    write(root, NOTES, "Notes on the engine, and on prices.\n");
    let report = sync(root);
    assert_eq!(report.behind, [FLOW], "{report:?}");
    assert_eq!(
        (report.unexplained, report.incomplete),
        (1, 1),
        "{report:?}"
    );

    let queue = explanations::queue(root, &Scope::default()).unwrap();
    assert_eq!(
        queue.waiting,
        Counts {
            behind: 1,
            unexplained: 1,
            incomplete: 1
        }
    );
    assert_eq!(queue.waiting.total(), 3);
    let listed: Vec<(&str, Why)> = queue
        .notes
        .iter()
        .map(|n| (n.path.as_str(), n.why))
        .collect();
    assert_eq!(
        listed,
        [
            (FLOW, Why::Behind),
            (BOOK, Why::Unexplained),
            (PRICE, Why::Incomplete)
        ]
    );
}

#[test]
fn a_brief_gives_the_section_about_tests_only_for_a_tested_note() {
    let dir = tested_repo();
    let root = dir.path();
    let brief = explanations::brief(root, PRICE).unwrap();
    let yours: Vec<&str> = brief.yours.iter().map(|y| y.heading.as_str()).collect();
    assert_eq!(yours, ["What it does", "How it works", TESTS, "Gotchas"]);
    // Listed like any section of the agent's: empty until written.
    let tests = &brief.yours[2];
    assert_eq!(
        (
            tests.text.as_str(),
            tests.written_by.as_str(),
            tests.prose_only
        ),
        ("", "nobody", false)
    );
    assert!(
        brief.rules.iter().any(|r| r == "Tested by"),
        "{:?}",
        brief.rules
    );

    // `OrderBook` is reached by no test: no section about tests is the
    // agent's, and `Tested by` is still the rules'.
    assert!(!entry(root, BOOK).tested);
    let brief = explanations::brief(root, BOOK).unwrap();
    assert!(!brief.yours.iter().any(|y| y.heading == TESTS));
    assert!(
        brief.rules.iter().any(|r| r == "Tested by"),
        "{:?}",
        brief.rules
    );
}

#[test]
fn the_section_about_tests_is_refused_for_a_note_no_test_reaches() {
    let dir = repo();
    let root = dir.path();
    let found = issues(submit(
        root,
        PRICE,
        &submission(root, PRICE, &[(TESTS, PROTECTS), ("Items", "Mine.")]),
    ));
    assert_eq!(
        found,
        [
            "`What the tests protect` is not a section of this note: no test reaches its code",
            "`Items` is not a section an agent writes in this kind of note; yours are: What it does, How it works, Gotchas",
        ]
    );
    assert_eq!(entry(root, PRICE).explained, None);
    // In a kind without that section, tests or none, the answer is the
    // general one.
    let found = issues(submit(
        root,
        FLOW,
        &submission(root, FLOW, &[(TESTS, PROTECTS)]),
    ));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with(
            "`What the tests protect` is not a section an agent writes in this kind of note; yours are: "
        ),
        "{found:?}"
    );

    // A note a test reaches has four.
    let dir = tested_repo();
    let root = dir.path();
    let found = issues(submit(
        root,
        PRICE,
        &submission(root, PRICE, &[("Items", "Mine.")]),
    ));
    assert_eq!(
        found,
        [
            "`Items` is not a section an agent writes in this kind of note; yours are: What it does, How it works, What the tests protect, Gotchas"
        ]
    );
}

#[test]
fn the_section_about_tests_alone_completes_an_incomplete_note() {
    let dir = tested_repo();
    let root = dir.path();
    let vault = root.join("obsidian");
    explain_price_but_its_tests(root);
    let before = explanations::waiting_counts(root).unwrap();
    assert_eq!(before.incomplete, 1);

    let outcome = submit(root, PRICE, &submission(root, PRICE, &[(TESTS, PROTECTS)]));
    assert_eq!(
        outcome,
        Outcome::Saved {
            path: PRICE.into(),
            sections: vec![
                "What it does".into(),
                "How it works".into(),
                TESTS.into(),
                "Gotchas".into()
            ],
            pictures: 0,
            waiting: Counts {
                incomplete: 0,
                ..before
            },
            behind: Vec::new(),
            kept: Vec::new(),
            message: None,
        }
    );
    let note = read(&vault, PRICE);
    for text in [DOES, WORKS, PROTECTS, GOTCHA] {
        assert!(note.contains(text), "{text} in {note}");
    }
    assert!(!every_why(root).iter().any(|(path, _)| path == PRICE));
    // What it was written from holds the test file the note lists.
    let saved = entry(root, PRICE);
    let from: Vec<String> = saved
        .explained
        .unwrap()
        .sources
        .into_iter()
        .map(|s| s.path)
        .collect();
    assert!(
        from.contains(&"crates/engine/tests/pricing.rs".to_string()),
        "{from:?}"
    );
    // A sync agrees: nothing is behind and nothing incomplete.
    let report = sync(root);
    assert!(report.behind.is_empty(), "{report:?}");
    assert_eq!(report.incomplete, 0);
}

/// The files the explanation of `note` was written from.
fn written_from(root: &Path, note: &str) -> Vec<String> {
    entry(root, note)
        .explained
        .unwrap()
        .sources
        .into_iter()
        .map(|s| s.path)
        .collect()
}

/// Explain `Price` in every section but the one about its tests, having
/// read [`NOTES`] beside its sources.
fn explain_price_from_notes(root: &Path) {
    let mut sent = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            ("Gotchas", GOTCHA),
        ],
    );
    sent.read = vec![NOTES.into()];
    assert!(matches!(submit(root, PRICE, &sent), Outcome::Saved { .. }));
    assert!(written_from(root, PRICE).contains(&NOTES.to_string()));
}

#[test]
fn a_file_that_is_gone_is_said_so_and_naming_it_in_read_clears_the_note() {
    let dir = tested_repo();
    let root = dir.path();
    explain_price_from_notes(root);
    std::fs::remove_file(root.join(NOTES)).unwrap();
    let report = sync(root);
    assert_eq!(report.behind, [PRICE], "{report:?}");

    let one = submission(root, PRICE, &[("How it works", WORKS)]);
    let Outcome::Saved {
        behind, message, ..
    } = submit(root, PRICE, &one)
    else {
        panic!("expected a saved note");
    };
    assert_eq!(behind, [format!("{NOTES} is gone")]);
    let message = message.unwrap();
    assert!(message.contains(&format!("`{NOTES}` is gone")), "{message}");
    assert!(!message.contains("` changed"), "{message}");
    assert!(message.contains("Get the brief again"), "{message}");
    assert!(message.contains("and the gone files named"), "{message}");
    assert!(!message.contains("the gone ones too"), "{message}");

    let mut named = submission(root, PRICE, &[("How it works", WORKS)]);
    named.read = vec![NOTES.into()];
    let Outcome::Saved {
        behind, message, ..
    } = submit(root, PRICE, &named)
    else {
        panic!("expected a saved note");
    };
    assert!(behind.is_empty() && message.is_none());
    assert!(!written_from(root, PRICE).contains(&NOTES.to_string()));
    let report = sync(root);
    assert!(report.behind.is_empty(), "{report:?}");
}

#[test]
fn the_answer_names_changed_and_gone_files_and_tells_the_writer_to_get_the_brief() {
    let dir = tested_repo();
    let root = dir.path();
    let other = "docs/other.txt";
    write(root, other, "Other notes.\n");
    let mut first = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            ("Gotchas", GOTCHA),
        ],
    );
    first.read = vec![NOTES.into(), other.into()];
    assert!(matches!(submit(root, PRICE, &first), Outcome::Saved { .. }));
    write(root, NOTES, "Notes on the engine, and on prices.\n");
    std::fs::remove_file(root.join(other)).unwrap();
    let one = submission(root, PRICE, &[("How it works", WORKS)]);
    let Outcome::Saved { message, .. } = submit(root, PRICE, &one) else {
        panic!("expected a saved note");
    };
    let message = message.unwrap();
    assert!(
        message.contains(&format!("`{NOTES}` changed and `{other}` is gone")),
        "{message}"
    );
    assert!(message.contains("Get the brief again"), "{message}");
    assert!(
        message.contains("with the new base and those files, the gone ones too, named in `read`"),
        "{message}"
    );
}

#[test]
fn an_over_limit_source_of_the_note_that_is_gone_turns_a_submit_back_to_a_sync() {
    let dir = tested_repo();
    let root = dir.path();
    // The scan recorded no hash for this source: the file was too large.
    let vault = root.join("obsidian");
    let mut meta = VaultMeta::load(&vault).unwrap();
    let id = meta.by_path(PRICE).unwrap().id.clone();
    let source = meta.notes.get(&id).unwrap().sources[0].path.clone();
    meta.notes.get_mut(&id).unwrap().sources[0].hash = String::new();
    meta.save(&vault).unwrap();
    let ready = submission(root, PRICE, &[("How it works", WORKS)]);
    assert!(matches!(submit(root, PRICE, &ready), Outcome::Saved { .. }));
    std::fs::remove_file(root.join(&source)).unwrap();
    let again = submission(root, PRICE, &[("How it works", WORKS)]);
    assert!(
        matches!(submit(root, PRICE, &again), Outcome::SyncFirst { .. }),
        "a gone source turns the submit back"
    );
}

#[test]
fn a_tests_section_the_note_lost_does_not_keep_the_carried_files() {
    let dir = tested_repo();
    let root = dir.path();
    let mut all = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            (TESTS, PROTECTS),
            ("Gotchas", GOTCHA),
        ],
    );
    all.read = vec![NOTES.into()];
    assert!(matches!(submit(root, PRICE, &all), Outcome::Saved { .. }));
    // No test reaches the code any more.
    std::fs::remove_file(root.join("crates/engine/tests/pricing.rs")).unwrap();
    sync(root);
    assert!(!entry(root, PRICE).tested);
    write(root, NOTES, "Notes on the engine, and on prices.\n");
    let report = sync(root);
    assert_eq!(report.behind, [PRICE], "{report:?}");

    // Every section the writer can send now: nothing is kept.
    let full = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            ("Gotchas", GOTCHA),
        ],
    );
    let Outcome::Saved { behind, kept, .. } = submit(root, PRICE, &full) else {
        panic!("expected a saved note");
    };
    assert!(behind.is_empty() && kept.is_empty(), "{behind:?} {kept:?}");
    let sections = entry(root, PRICE).explained.unwrap().sections;
    assert!(!sections.contains(&TESTS.to_string()), "{sections:?}");
    let report = sync(root);
    assert!(report.behind.is_empty(), "{report:?}");
}

#[test]
fn more_carried_files_than_a_submit_can_name_are_cleared_by_sending_every_section() {
    let dir = tested_repo();
    let root = dir.path();
    let files = |tag: &str| -> Vec<String> {
        (0..explanations::MAX_READ)
            .map(|i| format!("docs/{tag}{i}.txt"))
            .collect()
    };
    for path in files("a").iter().chain(files("b").iter()) {
        write(root, path, "one\n");
    }
    let mut first = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            ("Gotchas", GOTCHA),
        ],
    );
    first.read = files("a");
    assert!(matches!(submit(root, PRICE, &first), Outcome::Saved { .. }));
    let mut second = submission(root, PRICE, &[("How it works", WORKS)]);
    second.read = files("b");
    assert!(matches!(
        submit(root, PRICE, &second),
        Outcome::Saved { .. }
    ));
    for path in files("a").iter().chain(files("b").iter()) {
        write(root, path, "two\n");
    }
    let third = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    let Outcome::Saved {
        behind, message, ..
    } = submit(root, PRICE, &third)
    else {
        panic!("expected a saved note");
    };
    assert_eq!(behind.len(), 2 * explanations::MAX_READ);
    let message = message.unwrap();
    assert!(
        message.contains("more files than one submit can name"),
        "{message}"
    );
    assert!(
        message.contains("send the kept sections again"),
        "{message}"
    );

    let every = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            (TESTS, PROTECTS),
            ("Gotchas", GOTCHA),
        ],
    );
    let Outcome::Saved {
        behind, message, ..
    } = submit(root, PRICE, &every)
    else {
        panic!("expected a saved note");
    };
    assert!(behind.is_empty() && message.is_none());
    let report = sync(root);
    assert!(report.behind.is_empty(), "{report:?}");
}

#[test]
fn a_section_sent_alone_keeps_what_the_other_sections_were_written_from() {
    let dir = tested_repo();
    let root = dir.path();
    explain_price_from_notes(root);
    // The section about tests alone; the other three are kept, and so is
    // what their writer read.
    let alone = submission(root, PRICE, &[(TESTS, PROTECTS)]);
    assert!(matches!(submit(root, PRICE, &alone), Outcome::Saved { .. }));
    assert!(
        written_from(root, PRICE).contains(&NOTES.to_string()),
        "{:?}",
        written_from(root, PRICE)
    );
    write(root, NOTES, "Notes on the engine, and on prices.\n");
    let report = sync(root);
    assert_eq!(report.behind, [PRICE], "{report:?}");
    assert_eq!(entry(root, PRICE).behind, [format!("{NOTES} changed")]);

    // Sent alone again, the kept sections still stand on the file as it was
    // read: the note is behind until they are written again.
    let alone = submission(root, PRICE, &[(TESTS, PROTECTS)]);
    assert!(matches!(submit(root, PRICE, &alone), Outcome::Saved { .. }));
    assert_eq!(entry(root, PRICE).behind, [format!("{NOTES} changed")]);
    sync(root);
    assert_eq!(entry(root, PRICE).behind, [format!("{NOTES} changed")]);
}

#[test]
fn a_partial_submit_that_leaves_the_note_behind_says_so_and_the_queue_agrees() {
    let dir = tested_repo();
    let root = dir.path();
    explain_price_from_notes(root);
    write(root, NOTES, "Notes on the engine, and on prices.\n");
    let report = sync(root);
    assert_eq!(report.behind, [PRICE], "{report:?}");

    // One section, without the file its writer read: the others are kept.
    let one = submission(root, PRICE, &[("How it works", WORKS)]);
    let Outcome::Saved {
        behind,
        kept,
        message,
        waiting,
        ..
    } = submit(root, PRICE, &one)
    else {
        panic!("expected a saved note");
    };
    assert_eq!(behind, [format!("{NOTES} changed")]);
    assert_eq!(kept, ["What it does", "Gotchas"]);
    assert_eq!(waiting.behind, 1);
    let message = message.expect("the answer says the note still waits");
    assert!(message.contains(NOTES), "{message}");
    assert!(message.contains("What it does"), "{message}");
    assert!(message.contains("`read`"), "{message}");
    assert!(
        message.contains("send the kept sections again"),
        "{message}"
    );
    let queue = explanations::queue(root, &Scope::default()).unwrap();
    assert_eq!(queue.waiting.behind, 1);
    assert_eq!(queue.notes[0].path, PRICE);
    assert_eq!(queue.notes[0].behind, [format!("{NOTES} changed")]);

    // A sync after the submit says the same and writes nothing.
    let vault = root.join("obsidian");
    let before = read(&vault, PRICE);
    let report = sync(root);
    assert_eq!(report.behind, [PRICE], "{report:?}");
    assert!(report.written.is_empty(), "{report:?}");
    assert_eq!(read(&vault, PRICE), before);
    assert_eq!(entry(root, PRICE).behind, [format!("{NOTES} changed")]);
    let brief = explanations::brief(root, PRICE).unwrap();
    assert_eq!(brief.behind, [format!("{NOTES} changed")]);
    let to_clear = brief.to_clear.clone().expect("the brief says what to do");
    assert!(to_clear.contains(NOTES), "{to_clear}");
    assert!(to_clear.contains("name every changed file"), "{to_clear}");
    assert!(
        brief.sources.iter().any(|s| s.path == NOTES && s.changed),
        "{brief:?}"
    );

    // The file named among those read: the kept sections hold, and stay so.
    let mut named = submission(root, PRICE, &[("How it works", WORKS)]);
    named.read = vec![NOTES.into()];
    let Outcome::Saved {
        behind, message, ..
    } = submit(root, PRICE, &named)
    else {
        panic!("expected a saved note");
    };
    assert!(behind.is_empty());
    assert_eq!(message, None);
    assert!(entry(root, PRICE).behind.is_empty());
    assert_eq!(explanations::waiting_counts(root).unwrap().behind, 0);
    let report = sync(root);
    assert!(report.behind.is_empty(), "{report:?}");
    assert!(entry(root, PRICE).behind.is_empty());
}

#[test]
fn a_submission_that_writes_every_recorded_section_again_replaces_what_it_was_written_from() {
    let dir = tested_repo();
    let root = dir.path();
    explain_price_from_notes(root);
    let all = submission(
        root,
        PRICE,
        &[
            ("What it does", DOES),
            ("How it works", WORKS),
            (TESTS, PROTECTS),
            ("Gotchas", GOTCHA),
        ],
    );
    assert!(matches!(submit(root, PRICE, &all), Outcome::Saved { .. }));
    assert!(!written_from(root, PRICE).contains(&NOTES.to_string()));
    write(root, NOTES, "Notes on the engine, and on prices.\n");
    let report = sync(root);
    assert!(report.behind.is_empty(), "{report:?}");
    assert!(entry(root, PRICE).behind.is_empty());
}

#[test]
fn a_note_behind_the_code_that_lacks_the_section_about_tests_waits_as_behind() {
    let dir = tested_repo();
    let root = dir.path();
    let mut sent = submission(root, PRICE, &[("Gotchas", GOTCHA)]);
    sent.read = vec!["crates/engine/src/book.rs".into()];
    assert!(matches!(submit(root, PRICE, &sent), Outcome::Saved { .. }));
    let book = read(root, "crates/engine/src/book.rs")
        .replace("self.best = price;", "self.best = price; let _ = 0;");
    write(root, "crates/engine/src/book.rs", &book);
    let report = sync(root);
    assert_eq!(report.behind, [PRICE], "{report:?}");
    assert_eq!(report.incomplete, 0, "{report:?}");
    let price = every_why(root)
        .into_iter()
        .find(|(path, _)| path == PRICE)
        .unwrap();
    assert_eq!(price.1, Why::Behind);
    assert_eq!(explanations::waiting_counts(root).unwrap().incomplete, 0);
}
