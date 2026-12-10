use super::*;

#[test]
fn the_queue_lists_what_waits_and_counts_all_of_it() {
    let dir = repo();
    let root = dir.path();
    let meta = VaultMeta::load(&root.join("obsidian")).unwrap();
    let explainable = meta.notes.values().filter(|e| e.kind.explainable()).count();
    assert!(explainable > DEFAULT_LIMIT, "{explainable}");

    let queue = explanations::queue(root, &Scope::default()).unwrap();
    assert_eq!(
        queue.waiting,
        Counts {
            behind: 0,
            unexplained: explainable,
            incomplete: 0
        }
    );
    assert_eq!(explanations::waiting_counts(root).unwrap(), queue.waiting);
    assert_eq!(queue.matching, explainable);
    assert_eq!(queue.notes.len(), DEFAULT_LIMIT);
    assert!(queue.notes.iter().all(|n| n.why == Why::Unexplained));
    // By path, so that two calls list the same notes.
    let paths: Vec<&str> = queue.notes.iter().map(|n| n.path.as_str()).collect();
    let mut sorted = paths.clone();
    sorted.sort();
    assert_eq!(paths, sorted);
    // No map of the vault waits: nothing in one is an agent's to write.
    assert!(
        !paths
            .iter()
            .any(|p| p.ends_with("_index.md") || p.ends_with("_HOME.md"))
    );

    // The number asked for is kept within bounds.
    let all = explanations::queue(
        root,
        &Scope {
            limit: Some(500),
            ..Scope::default()
        },
    )
    .unwrap();
    assert_eq!(all.notes.len(), explainable.min(explanations::MAX_LIMIT));
    let one = explanations::queue(
        root,
        &Scope {
            limit: Some(0),
            ..Scope::default()
        },
    )
    .unwrap();
    assert_eq!(one.notes.len(), 1);

    // A folder of the vault, however it is written.
    for folder in ["01-Core/engine", "01-core\\engine\\", "./01-Core/engine/"] {
        let queue = explanations::queue(
            root,
            &Scope {
                folder: Some(folder.into()),
                limit: Some(20),
                ..Scope::default()
            },
        )
        .unwrap();
        assert!(
            queue.matching > 1 && queue.matching < explainable,
            "{folder}"
        );
        assert!(
            queue
                .notes
                .iter()
                .all(|n| n.path.starts_with("01-Core/engine/")),
            "{folder}"
        );
        assert_eq!(queue.waiting.unexplained, explainable);
    }

    // The notes about a file.
    let queue = explanations::queue(
        root,
        &Scope {
            files: vec!["crates\\engine\\src\\pricing.rs".into()],
            limit: Some(20),
            ..Scope::default()
        },
    )
    .unwrap();
    let paths: Vec<&str> = queue.notes.iter().map(|n| n.path.as_str()).collect();
    assert!(paths.contains(&PRICE), "{paths:?}");
    assert!(!paths.contains(&BOOK), "{paths:?}");
    let price = queue.notes.iter().find(|n| n.path == PRICE).unwrap();
    assert_eq!(price.title, "Price");
    assert_eq!(price.kind, NoteKind::Concept);
    assert_eq!(price.sources, ["crates/engine/src/pricing.rs"]);
}

#[test]
fn a_brief_says_which_sections_are_the_agents() {
    let dir = repo();
    let root = dir.path();
    let brief: Brief = explanations::brief(root, PRICE).unwrap();
    assert_eq!(brief.path, PRICE);
    assert_eq!(brief.title, "Price");
    assert_eq!(brief.text, read(root, &format!("obsidian/{PRICE}")));
    assert_eq!(brief.base, cw_vault::body_hash(&brief.text));
    // No test reaches `Price`, so the section about its tests is not one of
    // the agent's.
    assert!(!entry(root, PRICE).tested);
    let yours: Vec<&str> = brief.yours.iter().map(|y| y.heading.as_str()).collect();
    assert_eq!(yours, ["What it does", "How it works", "Gotchas"]);
    assert!(
        brief
            .yours
            .iter()
            .all(|y| y.written_by != "agent" && !y.prose_only)
    );
    let gotchas = &brief.yours[2];
    assert_eq!(
        (gotchas.written_by.as_str(), gotchas.text.as_str()),
        ("nobody", "")
    );
    assert_eq!(
        brief.rules,
        [
            "Source",
            "Items",
            "Depends on",
            "Used by",
            "Tested by",
            "See also"
        ]
    );
    assert_eq!(brief.sources.len(), 1);
    assert_eq!(brief.sources[0].path, "crates/engine/src/pricing.rs");
    assert!(!brief.sources[0].changed && !brief.sync_first && !brief.edited_by_hand);
    assert!(brief.behind.is_empty() && brief.pictures.is_empty());
    assert_eq!(brief.explained_by, None);
    assert_eq!(brief.limits.section_words, MAX_SECTION_WORDS);
    assert!(
        brief
            .limits
            .components
            .contains("Flow(steps: array, title?: string)")
    );
    assert!(brief.limits.pictures.contains("2 to 7 steps"));

    // By name too, as a person would say it.
    assert_eq!(explanations::brief(root, "price").unwrap().path, PRICE);

    // In a flow note the diagram is a fact inside a section of the agent's.
    let flow = explanations::brief(root, FLOW).unwrap();
    let works = flow
        .yours
        .iter()
        .find(|y| y.heading == "How it works")
        .unwrap();
    assert!(works.prose_only);
    assert!(flow.text.contains("```mermaid"));
    assert!(!works.text.contains("```"), "{}", works.text);

    // A map of the vault is no note an agent explains.
    let error = explanations::brief(root, "_HOME.md")
        .unwrap_err()
        .to_string();
    assert!(error.contains("no agent explains"), "{error}");
    assert!(explanations::brief(root, "No Such Note").is_err());
    assert!(explanations::brief(root, "../../secret.md").is_err());
}

#[test]
fn claimed_notes_are_left_out_of_the_queue_and_counted() {
    let dir = repo();
    let root = dir.path();
    let all = explanations::queue(
        root,
        &Scope {
            limit: Some(explanations::MAX_LIMIT),
            ..Scope::default()
        },
    )
    .unwrap();
    let first = all.notes[0].path.clone();
    let second = all.notes[1].path.clone();

    let queue = explanations::queue(
        root,
        &Scope {
            claimed: vec![first.clone(), second.clone()],
            limit: Some(explanations::MAX_LIMIT),
            ..Scope::default()
        },
    )
    .unwrap();
    assert_eq!(queue.claimed, 2);
    assert_eq!(queue.matching, all.matching);
    assert_eq!(queue.waiting, all.waiting);
    assert_eq!(queue.notes.len(), all.notes.len() - 2);
    assert!(
        queue
            .notes
            .iter()
            .all(|n| n.path != first && n.path != second)
    );

    // The limit applies after the held notes are out.
    let limited = explanations::queue(
        root,
        &Scope {
            claimed: vec![first.clone()],
            limit: Some(2),
            ..Scope::default()
        },
    )
    .unwrap();
    let paths: Vec<&str> = limited.notes.iter().map(|n| n.path.as_str()).collect();
    assert_eq!(paths, [second.as_str(), all.notes[2].path.as_str()]);
    assert_eq!(limited.claimed, 1);

    // A path no note fits is not counted.
    let none = explanations::queue(
        root,
        &Scope {
            claimed: vec!["nothing.md".into()],
            ..Scope::default()
        },
    )
    .unwrap();
    assert_eq!(none.claimed, 0);
}

#[test]
fn every_lists_all_waiting_notes_and_marks_the_claimed() {
    let dir = repo();
    let root = dir.path();
    let counts = explanations::waiting_counts(root).unwrap();
    let plain = explanations::every(root, &[]).unwrap();
    assert_eq!(plain.notes.len(), counts.total());
    assert_eq!(plain.waiting, counts);
    assert_eq!(plain.claimed, 0);
    assert!(plain.notes.iter().all(|n| !n.claimed));

    let held = plain.notes[1].path.clone();
    let marked = explanations::every(root, std::slice::from_ref(&held)).unwrap();
    assert_eq!(marked.notes.len(), counts.total());
    assert_eq!(marked.claimed, 1);
    let paths =
        |q: &explanations::Queue| q.notes.iter().map(|n| n.path.clone()).collect::<Vec<_>>();
    assert_eq!(paths(&marked), paths(&plain));
    for note in &marked.notes {
        assert_eq!(note.claimed, note.path == held);
    }
    // Behind first, then by path.
    assert!(
        plain
            .notes
            .windows(2)
            .all(|w| (w[0].why, &w[0].path) <= (w[1].why, &w[1].path))
    );
}
