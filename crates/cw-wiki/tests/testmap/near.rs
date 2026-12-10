use super::*;

#[test]
fn the_nearest_test_files_are_the_ones_fewest_steps_away() {
    let (dir, index) = near_fixture();
    let map = testmap::test_map(dir.path(), &index).unwrap();

    // Tests of its own, and no test file.
    let own = nearest(&map, &["src/own.rs"]);
    assert_eq!(own.inline_tests, 2);
    assert!(own.files.is_empty() && own.hops.is_none() && own.reached);
    assert_eq!(own.commands, ["cargo test -p demo --lib own::"]);

    // A test file one step away and one two steps away: only the first
    // tier. The unit tests of `user.rs`, one step away, are no test file.
    let base = nearest(&map, &["src/base.rs"]);
    assert_eq!(base.inline_tests, 0);
    assert_eq!(base.files, ["tests/near.rs"]);
    assert_eq!((base.hops, base.more, base.reached), (Some(1), 0, true));
    assert_eq!(base.commands, ["cargo test -p demo --test near"]);

    // Three steps is near enough; four is not, though a test reaches it.
    let l1 = nearest(&map, &["src/l1.rs"]);
    assert_eq!(
        (l1.files.as_slice(), l1.hops),
        (&["tests/top.rs".to_string()][..], Some(3))
    );
    let deep = nearest(&map, &["src/deep.rs"]);
    assert!(deep.files.is_empty() && deep.hops.is_none() && deep.commands.is_empty());
    assert!(
        deep.reached,
        "a test reaches it, only farther than three steps"
    );

    // Nothing reaches it at all.
    let lonely = nearest(&map, &["src/lonely.rs"]);
    assert_eq!(lonely, testmap::NearTests::default());
    assert!(!lonely.reached);

    // Ten test files at one step: eight listed, two counted.
    let hub = nearest(&map, &["src/hub.rs"]);
    let listed: Vec<String> = (1..=8).map(|n| format!("tests/h{n:02}.rs")).collect();
    assert_eq!(hub.files, listed);
    assert_eq!((hub.more, hub.hops), (2, Some(1)));
    assert_eq!(hub.commands.len(), 8);
    assert_eq!(hub.commands[0], "cargo test -p demo --test h01");

    // Several files: the smallest step count over all of them, and the
    // inline tests of the files themselves first among the commands.
    let both = nearest(&map, &["src/deep.rs", "src/l3.rs"]);
    assert_eq!(
        (both.files.as_slice(), both.hops),
        (&["tests/top.rs".to_string()][..], Some(1))
    );
    let both = nearest(&map, &["src/own.rs", "src/base.rs"]);
    assert_eq!(both.inline_tests, 2);
    assert_eq!(both.files, ["tests/near.rs"]);
    assert_eq!(
        both.commands,
        [
            "cargo test -p demo --lib own::",
            "cargo test -p demo --test near"
        ]
    );
}

#[test]
fn check_notes_each_file_no_test_reaches() {
    let (dir, index) = fixture();
    let findings = cw_wiki::ci::check(dir.path(), &index).unwrap();
    let unreached: Vec<&cw_wiki::ci::CheckFinding> = findings
        .iter()
        .filter(|f| f.rule == "tests/unreached")
        .collect();
    assert_eq!(unreached.len(), 1, "{findings:?}");
    assert_eq!(unreached[0].file, "crates/lib/src/lonely.rs");
    assert_eq!(unreached[0].level, cw_wiki::ci::Level::Note);
    assert_eq!(unreached[0].line, 0);
    assert_eq!(unreached[0].message, "No test reaches this file.");
    // A note never fails the default gate.
    assert!(!cw_wiki::ci::fails(&findings, cw_wiki::ci::Level::Error));
}
