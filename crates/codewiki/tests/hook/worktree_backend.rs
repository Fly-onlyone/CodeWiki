//! The hook in linked worktrees, and the backend's part of a card.

use super::*;

#[test]
fn a_file_in_a_linked_worktree_gets_its_card_from_the_worktrees_own_vault() {
    let data = tempfile::tempdir().unwrap();
    let (project, _holder, linked) = project_and_worktree();
    let input = edit_of("s1", &linked, 0);
    let card = context(&tool_use(&linked, data.path(), &input));
    assert!(card.contains("File0 says WORKTREE."), "{card}");
    assert_eq!(tool_use(&linked, data.path(), &input), "");
    // The main checkout reads its own.
    let main = context(&tool_use(
        project.path(),
        data.path(),
        &edit_of("s2", project.path(), 0),
    ));
    assert!(
        main.contains("File0 does its work.") && !main.contains("WORKTREE"),
        "{main}"
    );
    // A linked worktree never asks the backend, whatever runs: its part is skipped.
    let line = log_lines(data.path()).remove(0);
    assert!(line.ends_with(" skipped"), "{line}");
}

#[test]
fn a_worktree_nested_in_the_checkout_gets_its_own_cards_and_leaves_the_checkout_unsearched() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    git(project.path(), &["init", "-q", "-b", "main"]);
    git(project.path(), &["add", "-A", "-f"]);
    git(project.path(), &["commit", "-q", "-m", "first"]);
    let linked = project.path().join(".claude").join("worktrees").join("wt");
    git(
        project.path(),
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "nested",
        ],
    );
    std::fs::write(
        linked.join("obsidian/01-Core/File0 Module.md"),
        note_text(0, "says NESTED WORKTREE"),
    )
    .unwrap();
    // The file's path as the host gives it: absolute, with the platform's separators.
    let file = linked.join("src").join("file0.rs");

    // Claude Code: the card quotes the worktree's text, not the checkout's.
    let edit = call(
        "s1",
        &linked,
        "Edit",
        serde_json::json!({ "file_path": file }),
    );
    let card = context(&tool_use(&linked, data.path(), &edit));
    assert!(card.contains("File0 says NESTED WORKTREE."), "{card}");
    assert!(!card.contains("does its work"), "{card}");

    // Codex: no project variable, a relative path read against its cwd.
    let patch = call(
        "s2",
        &linked,
        "apply_patch",
        serde_json::json!({ "command": "*** Begin Patch\n*** Update File: src/file0.rs\n@@\n+x\n*** End Patch" }),
    );
    let answer = tool_use_as(&linked, data.path(), &patch.to_string(), &codex_args());
    let card = context(&answer);
    assert!(card.contains("File0 says NESTED WORKTREE."), "{card}");
    assert!(!card.contains("does its work"), "{card}");

    // A linked worktree never asks the backend: every card's part is skipped.
    let lines = log_lines(data.path());
    assert_eq!(lines.len(), 2, "{lines:?}");
    for line in &lines {
        assert!(line.ends_with(" skipped"), "{line}");
    }

    // The checkout is another project than the session's: a search there gets
    // no reminder, while one in the session's own worktree does.
    let outside = call(
        "s3",
        &linked,
        "Grep",
        serde_json::json!({ "pattern": "x", "path": project.path() }),
    );
    assert_eq!(tool_use(&linked, data.path(), &outside), "");
    let inside = call(
        "s3",
        &linked,
        "Grep",
        serde_json::json!({ "pattern": "x", "path": linked.join("src") }),
    );
    assert!(context(&tool_use(&linked, data.path(), &inside)).contains("search_codebase"));
}

#[test]
fn a_backend_that_runs_adds_who_imports_the_file() {
    warm_up();
    let project = hand_made(1);
    let importers: Vec<String> = (0..13).map(|n| format!("src/user{n}.rs")).collect();
    let importers: Vec<&str> = importers.iter().map(String::as_str).collect();
    // The hook gives the backend 300 ms in all. A loaded machine (a build
    // beside the tests, a scan of the new binary) can miss that, and the card
    // then comes without the importers, as the test below wants of a backend
    // that does not answer. So up to three runs, each with a data folder of
    // its own, and the one whose backend answered in time is checked.
    let mut runs = 0;
    let (data, card) = loop {
        runs += 1;
        let data = tempfile::tempdir().unwrap();
        fake_backend(data.path(), project.path(), &importers, false);
        let card = context(&tool_use(
            project.path(),
            data.path(),
            &edit_of("s1", project.path(), 0),
        ));
        if runs == 3 || log_lines(data.path()).last().unwrap().ends_with(" yes") {
            break (data, card);
        }
    };
    println!("{card}");
    assert!(
        card.contains("Imported by 13 files: src/user0.rs, "),
        "{card}"
    );
    assert!(card.contains("src/user9.rs and 3 more."), "{card}");
    assert!(!card.contains("src/user10.rs") && !card.contains("Who uses this file"));
    assert!(log_lines(data.path()).last().unwrap().ends_with(" yes"));
}

#[test]
fn a_backend_that_does_not_answer_costs_its_budget_and_the_card_still_comes() {
    warm_up();
    let project = hand_made(1);
    let edit = edit_of("s1", project.path(), 0);
    // The same run with no backend at all, timed the same way.
    let alone = tempfile::tempdir().unwrap();
    let started = std::time::Instant::now();
    assert!(tool_use(project.path(), alone.path(), &edit).contains("PreToolUse"));
    let base = started.elapsed();
    let data = tempfile::tempdir().unwrap();
    let named = fake_backend(data.path(), project.path(), &[], true);
    let started = std::time::Instant::now();
    let card = context(&tool_use(project.path(), data.path(), &edit));
    let took = started.elapsed();
    assert!(
        card.contains("What it does:\n> File0") && card.contains("Who uses this file"),
        "{card}"
    );
    assert!(!card.contains("Imported by"), "{card}");
    // The budget is 300 ms; one of 2 s would not fit here.
    assert!(
        took < base + std::time::Duration::from_millis(1_500),
        "{took:?}, {base:?} without a backend"
    );
    assert!(log_lines(data.path())[0].ends_with(" no"));
    assert_no_backend_started(data.path(), Some(&named));
}

#[test]
fn no_backend_gives_the_note_part_and_starts_none() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    // A backend.json that names nothing that listens.
    let named = r#"{"url":"http://127.0.0.1:9","token":"t"}"#;
    std::fs::write(data.path().join("backend.json"), named).unwrap();
    let card = context(&tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 0),
    ));
    assert!(
        card.contains("What it does:\n> File0") && card.contains("Who uses this file"),
        "{card}"
    );
    assert!(log_lines(data.path())[0].ends_with(" no"));
    assert_no_backend_started(data.path(), Some(named));
    // And none at all.
    let bare = tempfile::tempdir().unwrap();
    let card = context(&tool_use(
        project.path(),
        bare.path(),
        &edit_of("s2", project.path(), 0),
    ));
    assert!(card.contains("Who uses this file"));
    assert!(log_lines(bare.path())[0].ends_with(" no"));
    assert_no_backend_started(bare.path(), None);
}

#[test]
fn a_backend_named_on_this_machine_is_asked_and_one_on_another_is_never_called() {
    warm_up();
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let url = stand_in_backend(project.path(), &["src/user.rs"], false);
    // `CODEWIKI_URL` on a loopback address: this machine's backend. (The
    // stand-in listens on IPv4 only, so `localhost`, which may resolve to
    // `::1` first, is left to the unit test of the address.)
    let (card, log) = card_with(
        project.path(),
        data.path(),
        "s1",
        &[("CODEWIKI_URL", &url), ("CODEWIKI_TOKEN", "t")],
    );
    assert!(card.contains("Imported by 1 file: src/user.rs."), "{card}");
    assert!(log.ends_with(" yes"), "{log}");
    // Another machine's: the part is skipped, without a call.
    let started = std::time::Instant::now();
    let (card, log) = card_with(
        project.path(),
        data.path(),
        "s3",
        &[("CODEWIKI_URL", ANOTHER_MACHINE), ("CODEWIKI_TOKEN", "t")],
    );
    assert!(card.contains("Who uses this file"), "{card}");
    assert!(log.ends_with(" skipped"), "not asked: {log}");
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
}

#[test]
fn a_saved_backend_on_another_machine_is_never_called() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    std::fs::write(
        data.path().join("remote.json"),
        serde_json::json!({ "url": ANOTHER_MACHINE, "use": true }).to_string(),
    )
    .unwrap();
    let (card, log) = card_with(project.path(), data.path(), "s1", &[]);
    assert!(card.contains("Who uses this file"), "{card}");
    assert!(log.ends_with(" skipped"), "not asked: {log}");
}

#[cfg(windows)]
#[test]
fn a_saved_backend_on_this_machine_is_asked() {
    warm_up();
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let url = stand_in_backend(project.path(), &["src/user.rs"], false);
    let token = cw_core::secret::protect("t").unwrap();
    std::fs::write(
        data.path().join("remote.json"),
        serde_json::json!({ "url": url, "use": true, "token": { "dpapi": token } }).to_string(),
    )
    .unwrap();
    let (card, log) = card_with(project.path(), data.path(), "s1", &[]);
    assert!(card.contains("Imported by 1 file: src/user.rs."), "{card}");
    assert!(log.ends_with(" yes"), "{log}");
}

#[test]
fn codex_finds_the_sessions_project_in_its_input() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(2);
    let elsewhere = bare_project();
    // Codex names no project folder in the environment; the input's `cwd` is
    // the session's folder, wherever the hook runs.
    let patch = |file: &str| serde_json::json!({ "command": format!("*** Begin Patch\n*** Update File: {file}\n@@\n+x\n*** End Patch") });
    let input = call("c1", project.path(), "apply_patch", patch("src/file0.rs"));
    let answer = hook_run(
        elsewhere.path(),
        data.path(),
        &input.to_string(),
        &codex_args(),
        &[],
    );
    assert!(context(&answer).contains("`src/file0.rs`"), "{answer}");
    // Its first search there, too.
    let search = call(
        "c1",
        project.path(),
        "Bash",
        serde_json::json!({ "command": "cd src && rg foo" }),
    );
    let answer = hook_run(
        elsewhere.path(),
        data.path(),
        &search.to_string(),
        &codex_args(),
        &[],
    );
    assert!(context(&answer).contains("`search_codebase`"), "{answer}");
    // With no `cwd`, the folder the hook runs in.
    let absolute = project.path().join("src/file1.rs");
    let mut input = call(
        "c2",
        project.path(),
        "apply_patch",
        patch(absolute.to_str().unwrap()),
    );
    input.as_object_mut().unwrap().remove("cwd");
    let answer = hook_run(
        elsewhere.path(),
        data.path(),
        &input.to_string(),
        &codex_args(),
        &[],
    );
    assert_eq!(answer, "", "a folder with no wiki");
    let answer = hook_run(
        project.path(),
        data.path(),
        &input.to_string(),
        &codex_args(),
        &[],
    );
    assert!(context(&answer).contains("`src/file1.rs`"), "{answer}");
    // Claude Code without its variable is silent, whatever the input says.
    let edit = edit_of("c3", project.path(), 0).to_string();
    let answer = hook_run(
        project.path(),
        data.path(),
        &edit,
        &["hook", "tool-use"],
        &[],
    );
    assert_eq!(answer, "");
}

#[test]
fn parallel_edits_of_one_agent_keep_every_card_they_give() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(8);
    let (root, data_dir) = (project.path().to_path_buf(), data.path().to_path_buf());
    // Eight hooks at the same moment, each at the first edit of its own file.
    let hooks: Vec<_> = (0..8)
        .map(|n| {
            let (root, data_dir) = (root.clone(), data_dir.clone());
            std::thread::spawn(move || tool_use(&root, &data_dir, &edit_of("s1", &root, n)))
        })
        .collect();
    let answers: Vec<String> = hooks.into_iter().map(|h| h.join().unwrap()).collect();
    let given: Vec<usize> = (0..8).filter(|&n| !answers[n].is_empty()).collect();
    assert!(!given.is_empty());
    // Every card given is kept, and nothing else: a hook that could not take
    // the lock said nothing and kept nothing.
    let values = kept_values(data.path(), "s1", "main");
    assert_eq!(values.len(), given.len(), "{values:?}");
    for &n in &given {
        let name = format!("src/file{n}.rs");
        assert!(context(&answers[n]).contains(&format!("`{name}`")));
        assert!(
            values
                .iter()
                .any(|v| v.starts_with("card:") && v.ends_with(&name))
        );
    }
    // A file that got its card is silent at its next edit; the others get theirs.
    for n in 0..8 {
        let answer = tool_use(
            project.path(),
            data.path(),
            &edit_of("s1", project.path(), n),
        );
        assert_eq!(answer.is_empty(), given.contains(&n), "file{n}: {answer}");
    }
    assert_eq!(kept_values(data.path(), "s1", "main").len(), 8);
    assert_eq!(log_lines(data.path()).len(), 8, "one card for each file");
}
