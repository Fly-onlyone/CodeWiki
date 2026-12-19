//! The hook at the end of an agent's turn: the order to sync, once for each commit.

use super::*;

#[test]
fn the_end_of_a_turn_orders_one_sync_for_each_commit() {
    let data = tempfile::tempdir().unwrap();
    let project = project_in_git(data.path());
    let root = project.path();

    // Up to date: nothing is said, turn after turn.
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    assert_eq!(turn_end(root, data.path(), TURN_END), "");

    // The agent commits a change to the code: one order, in the form that
    // makes Claude Code go on.
    change_code(root, "//! Demo crate.\npub fn run() {}\npub fn more() {}\n");
    let reason = order(&turn_end(root, data.path(), TURN_END));
    assert!(
        reason.starts_with("CodeWiki: the wiki is behind the code")
            && reason.contains("call the MCP tool `sync_wiki` once")
            && reason.contains("`codewiki:note-writer`")
            && reason.contains("Do not write these notes yourself."),
        "{reason}"
    );
    // The turn that follows the order, and every later one: nothing, even
    // though no sync ran. The agent may have declined, or the sync failed.
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    assert_eq!(turn_end(root, data.path(), TURN_END), "");

    // After the sync and another commit of code, the next order.
    sync(root, data.path());
    commit_all(root, "the wiki again");
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    change_code(root, "//! Demo crate.\npub fn run() {}\n");
    order(&turn_end(root, data.path(), TURN_END));

    // The hook wrote nothing in the repository; what it keeps is in the
    // data folder.
    assert_eq!(changed(root), "");
    let kept: Vec<_> = std::fs::read_dir(data.path().join("hook-head"))
        .unwrap()
        .collect();
    assert_eq!(kept.len(), 1);
}

#[test]
fn the_end_of_a_turn_orders_nothing_for_what_a_sync_would_not_read() {
    let data = tempfile::tempdir().unwrap();
    let project = project_in_git(data.path());
    let root = project.path();
    // The guide is named in `.codewikiignore`; `.idea` is an editor's.
    std::fs::create_dir_all(root.join("docs/guide")).unwrap();
    std::fs::write(root.join("docs/guide/page.md"), "# Page\n").unwrap();
    commit_all(root, "the guide");
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    std::fs::create_dir(root.join(".idea")).unwrap();
    std::fs::write(root.join(".idea/workspace.xml"), "<project/>\n").unwrap();
    commit_all(root, "the editor");
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    // A change that is not committed orders nothing either.
    std::fs::write(
        root.join("src/lib.rs"),
        "//! Demo crate.\npub fn other() {}\n",
    )
    .unwrap();
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    // Once it is committed, it does.
    commit_all(root, "code");
    order(&turn_end(root, data.path(), TURN_END));
}

#[test]
fn the_end_of_a_turn_is_silent_whenever_an_order_must_not_be_given() {
    let data = tempfile::tempdir().unwrap();
    let project = project_in_git(data.path());
    let root = project.path();
    change_code(root, "//! Demo crate.\npub fn run() {}\npub fn more() {}\n");

    // Already held by a hook's order, plan mode, and a host that pipes in
    // nothing the hook can read.
    for stdin in [
        r#"{"stop_hook_active":true,"permission_mode":"default"}"#,
        r#"{"stop_hook_active":false,"permission_mode":"plan"}"#,
        "{ not json",
        "",
        "[]",
        "\"text\"",
    ] {
        assert_eq!(turn_end(root, data.path(), stdin), "", "{stdin}");
    }
    // Another host.
    let codex = hook_with_stdin(
        root,
        data.path(),
        &["hook", "stop", "--agent", "codex"],
        TURN_END,
    );
    assert!(codex.status.success());
    assert_eq!(stdout(&codex), "");

    // Auto explaining is off.
    std::fs::write(data.path().join("auto-explain.txt"), "off").unwrap();
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    std::fs::remove_file(data.path().join("auto-explain.txt")).unwrap();

    // The folder is kept from coding agents, or the list cannot be read.
    close_folders(data.path(), &[root]);
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    std::fs::write(data.path().join("agents-off.json"), "{").unwrap();
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    std::fs::remove_file(data.path().join("agents-off.json")).unwrap();

    // A linked worktree, whose wiki is merged back with its branch.
    let holder = tempfile::tempdir().unwrap();
    let linked = holder.path().join("linked");
    git(
        root,
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    assert_eq!(turn_end(&linked, data.path(), TURN_END), "");

    // None of these used up the order: the commit is still asked for.
    order(&turn_end(root, data.path(), TURN_END));
    assert_eq!(changed(root), "");
}

#[test]
fn the_end_of_a_turn_never_orders_a_first_wiki() {
    let data = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    git(root, &["init", "-q", "-b", "main"]);
    commit_all(root, "first");
    assert_eq!(turn_end(root, data.path(), TURN_END), "");
    assert!(!root.join("obsidian").exists());
}

/// One commit is ordered for once: by the briefing at the start of a
/// session, or at the end of a turn, never by both.
#[test]
fn an_order_at_the_start_of_a_session_is_not_repeated_at_the_end_of_a_turn() {
    let data = tempfile::tempdir().unwrap();
    let project = project_in_git(data.path());
    let root = project.path();
    change_code(root, "//! Demo crate.\npub fn run() {}\npub fn more() {}\n");

    let briefing = hook_with_stdin(
        root,
        data.path(),
        &["hook", "session-start"],
        &start("startup"),
    );
    let text = stdout(&briefing);
    assert!(
        text.contains("The wiki is stale") && text.contains("`codewiki:note-writer`"),
        "{text}"
    );
    assert_eq!(turn_end(root, data.path(), TURN_END), "");

    // A session that is only told the facts orders nothing, so the end of
    // its first turn does.
    change_code(
        root,
        "//! Demo crate.\npub fn run() {}\npub fn third() {}\n",
    );
    let briefing = hook_with_stdin(
        root,
        data.path(),
        &["hook", "session-start"],
        &start("compact"),
    );
    assert!(stdout(&briefing).contains("The wiki is stale"));
    order(&turn_end(root, data.path(), TURN_END));

    // A new session asks again for a commit an earlier one was ordered for.
    let again = hook_with_stdin(
        root,
        data.path(),
        &["hook", "session-start"],
        &start("startup"),
    );
    assert!(
        stdout(&again).contains("`codewiki:note-writer`"),
        "{}",
        stdout(&again)
    );
    assert_eq!(changed(root), "");
}
