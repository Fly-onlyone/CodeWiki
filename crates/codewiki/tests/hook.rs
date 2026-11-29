//! `codewiki hook session-start` as an agent host runs it: it briefs, and it
//! never fails.

use std::path::Path;
use std::process::{Command, Output};

/// Run the binary in `dir` against its own data folder `data`, so no test
/// reads the developer's real settings or list of closed folders.
fn codewiki(dir: &Path, data: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(dir)
        .args(args)
        .env("CODEWIKI_DATA_DIR", data)
        // The host's project folder must not leak into the test.
        .env_remove("CLAUDE_PROJECT_DIR")
        .output()
        .expect("the codewiki binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn briefs_an_agent_in_a_repository_without_a_wiki() {
    let dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let output = codewiki(dir.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("no wiki has been generated"), "{text}");
    assert!(text.contains("`get_overview`") && text.contains("`get_context`"));
    assert!(
        !dir.path().join("obsidian").exists(),
        "a hook writes nothing"
    );
}

#[test]
fn briefs_from_a_subfolder_of_a_repository_with_a_wiki() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\n",
    )
    .unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("src/lib.rs"),
        "//! Demo crate.\npub fn run() {}\n",
    )
    .unwrap();
    let data = tempfile::tempdir().unwrap();
    let init = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(dir.path())
        .arg("init")
        .env("CODEWIKI_DATA_DIR", data.path())
        // No model and no embedding service: the structural wiki is enough.
        .env_remove("CODEWIKI_LLM")
        .env_remove("CODEWIKI_EMBED")
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );

    let output = codewiki(
        &dir.path().join("src"),
        data.path(),
        &["hook", "session-start"],
    );
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(
        text.contains("Its home note is `obsidian/_HOME.md`."),
        "{text}"
    );
    assert!(text.contains("Pending proposals: 0."), "{text}");
}

#[test]
fn never_fails_and_prints_nothing_on_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    for args in [
        &["--repo", "does/not/exist", "hook", "session-start"][..],
        &["hook", "no-such-event"],
        &["hook"],
        &["hook", "session-start", "--unknown-flag"],
        &["hook", "session-start", "--agent", "bogus"],
        &["--repo", "does/not/exist", "hook", "stop"],
        &["hook", "stop"],
        &["hook", "stop", "--unknown-flag"],
        &["hook", "stop", "--agent", "bogus"],
    ] {
        let output = codewiki(dir.path(), data.path(), args);
        assert!(output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {}", stdout(&output));
    }
    // A broken manifest is an error like any other.
    std::fs::create_dir_all(dir.path().join("obsidian/.codewiki")).unwrap();
    std::fs::write(
        dir.path().join("obsidian/.codewiki/manifest.json"),
        "{ nope",
    )
    .unwrap();
    let output = codewiki(dir.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
    let output = hook_with_stdin(dir.path(), data.path(), &["hook", "stop"], TURN_END);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

/// A project with a wiki in `src`'s parent, as the briefing test above makes
/// one; `data` is the data folder the run uses.
fn project_with_wiki(data: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"demo\"\n",
    )
    .unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("src/lib.rs"),
        "//! Demo crate.\npub fn run() {}\n",
    )
    .unwrap();
    let init = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(dir.path())
        .arg("init")
        .env("CODEWIKI_DATA_DIR", data)
        .env_remove("CODEWIKI_LLM")
        .env_remove("CODEWIKI_EMBED")
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    dir
}

/// Write the list of folders closed to coding agents into `data`.
fn close_folders(data: &Path, folders: &[&Path]) {
    let folders: Vec<String> = folders
        .iter()
        .map(|folder| folder.canonicalize().unwrap().display().to_string())
        .collect();
    let document = serde_json::json!({ "version": 1, "folders": folders });
    std::fs::write(data.join("agents-off.json"), document.to_string()).unwrap();
}

#[test]
fn a_listed_project_gets_no_briefing() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    close_folders(data.path(), &[project.path()]);
    let output = codewiki(project.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn a_listed_parent_silences_a_subfolder() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    close_folders(data.path(), &[project.path()]);
    let output = codewiki(
        &project.path().join("src"),
        data.path(),
        &["hook", "session-start"],
    );
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn a_listed_vault_root_silences_the_hook() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    std::fs::create_dir(project.path().join("src/inner")).unwrap();
    close_folders(data.path(), &[project.path()]);
    let output = codewiki(
        &project.path().join("src/inner"),
        data.path(),
        &["hook", "session-start"],
    );
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn a_project_that_holds_a_listed_folder_gets_no_briefing() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    close_folders(data.path(), &[&project.path().join("src")]);
    let output = codewiki(project.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn a_vault_root_that_holds_a_listed_folder_silences_the_hook() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    // The session starts in `docs`; the vault root above it holds `src`.
    std::fs::create_dir(project.path().join("docs")).unwrap();
    close_folders(data.path(), &[&project.path().join("src")]);
    let output = codewiki(
        &project.path().join("docs"),
        data.path(),
        &["hook", "session-start"],
    );
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn a_broken_list_silences_the_hook() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    std::fs::write(data.path().join("agents-off.json"), "{").unwrap();
    let output = codewiki(project.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn an_unlisted_project_still_gets_its_briefing() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    let other = tempfile::tempdir().unwrap();
    close_folders(data.path(), &[other.path()]);
    let output = codewiki(project.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("Pending proposals: 0."), "{text}");
}

const FACTS: &str = "write notes when the user asks";

/// Run the hook with `stdin` piped in, then closed.
fn hook_with_stdin(dir: &Path, data: &Path, args: &[&str], stdin: &str) -> Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(dir)
        .args(args)
        .env("CODEWIKI_DATA_DIR", data)
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the codewiki binary runs");
    // The hook may exit before it reads; a broken pipe is not a failure.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    child.wait_with_output().unwrap()
}

fn start(source: &str) -> String {
    format!(r#"{{"source":"{source}","permission_mode":"default"}}"#)
}

#[test]
fn a_fresh_claude_code_session_is_ordered_to_launch_the_agent() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    for source in ["startup", "resume", "clear"] {
        let output = hook_with_stdin(
            project.path(),
            data.path(),
            &["hook", "session-start"],
            &start(source),
        );
        assert!(output.status.success());
        let text = stdout(&output);
        assert!(text.contains("`codewiki:note-writer`"), "{source}: {text}");
        assert!(!text.contains(FACTS), "{text}");
    }
}

#[test]
fn a_fresh_codex_session_is_ordered_to_use_the_skill() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    let output = hook_with_stdin(
        project.path(),
        data.path(),
        &["hook", "session-start", "--agent", "codex"],
        &start("startup"),
    );
    assert!(output.status.success());
    let text = stdout(&output);
    assert!(text.contains("with the `write-notes` skill"), "{text}");
    assert!(!text.contains("note-writer"), "{text}");
}

#[test]
fn other_sessions_get_the_facts() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    let cases = [
        start("compact"),
        start("fork"),
        r#"{"source":"startup","permission_mode":"plan"}"#.to_string(),
        "{ not json".to_string(),
        String::new(),
    ];
    for stdin in cases {
        let output = hook_with_stdin(
            project.path(),
            data.path(),
            &["hook", "session-start"],
            &stdin,
        );
        assert!(output.status.success(), "{stdin}");
        let text = stdout(&output);
        assert!(text.contains(FACTS), "{stdin}: {text}");
    }
}

#[test]
fn the_switch_off_gives_the_facts() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    std::fs::write(data.path().join("auto-explain.txt"), "off").unwrap();
    let output = hook_with_stdin(
        project.path(),
        data.path(),
        &["hook", "session-start"],
        &start("startup"),
    );
    let text = stdout(&output);
    assert!(
        text.contains(FACTS) && !text.contains("note-writer"),
        "{text}"
    );
}

/// Run git in `dir` with a fixed author, and fail the test when it fails.
fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=Ann", "-c", "user.email=dev@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .expect("git is installed");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_linked_worktree_gets_the_facts() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    git(project.path(), &["init", "-q", "-b", "main"]);
    git(project.path(), &["add", "-A", "-f"]);
    git(project.path(), &["commit", "-q", "-m", "first"]);
    // The main checkout is ordered; its linked worktree is not.
    let main = hook_with_stdin(
        project.path(),
        data.path(),
        &["hook", "session-start"],
        &start("startup"),
    );
    assert!(stdout(&main).contains("note-writer"), "{}", stdout(&main));
    let holder = tempfile::tempdir().unwrap();
    let linked = holder.path().join("linked");
    git(
        project.path(),
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    let output = hook_with_stdin(
        &linked,
        data.path(),
        &["hook", "session-start"],
        &start("startup"),
    );
    let text = stdout(&output);
    assert!(
        text.contains(FACTS) && !text.contains("note-writer"),
        "{text}"
    );
}

#[test]
fn a_worktree_inside_the_checkout_with_no_vault_gets_the_facts() {
    use std::io::Write;
    use std::process::Stdio;
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    // The vault is not committed, so the worktree has none and the hook
    // finds the main checkout's vault above it.
    git(project.path(), &["init", "-q", "-b", "main"]);
    git(project.path(), &["add", "Cargo.toml", "src"]);
    git(project.path(), &["commit", "-q", "-m", "first"]);
    let linked = project.path().join(".claude/worktrees/x");
    git(
        project.path(),
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    assert!(!linked.join("obsidian").exists());
    // The main checkout is ordered.
    let main = hook_with_stdin(
        project.path(),
        data.path(),
        &["hook", "session-start"],
        &start("startup"),
    );
    assert!(stdout(&main).contains("note-writer"), "{}", stdout(&main));
    // The host names the worktree as the project folder and runs the hook
    // from somewhere else.
    let elsewhere = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(elsewhere.path())
        .args(["hook", "session-start"])
        .env("CODEWIKI_DATA_DIR", data.path())
        .env("CLAUDE_PROJECT_DIR", &linked)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the codewiki binary runs");
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(start("startup").as_bytes());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = stdout(&output);
    // The briefing is the main checkout's wiki, without the order.
    assert!(
        text.contains("Its home note is `obsidian/_HOME.md`."),
        "{text}"
    );
    assert!(
        text.contains(FACTS) && !text.contains("codewiki:note-writer"),
        "{text}"
    );
}

#[test]
fn an_open_stdin_does_not_hold_the_session() {
    use std::process::Stdio;
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    let mut child = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(project.path())
        .args(["hook", "session-start"])
        .env("CODEWIKI_DATA_DIR", data.path())
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // Keep the pipe: the host never closes it.
    let _stdin = child.stdin.take();
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            return;
        }
        if started.elapsed() > std::time::Duration::from_secs(3) {
            let _ = child.kill();
            panic!("the hook waited for stdin");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// What Claude Code pipes to the hook at the end of a turn that no hook
/// held.
const TURN_END: &str = r#"{"stop_hook_active":false,"permission_mode":"default"}"#;

/// A project in git whose wiki is up to date with `HEAD` and committed;
/// `data` is the data folder the run uses.
fn project_in_git(data: &Path) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"demo\"\n").unwrap();
    std::fs::write(root.join(".codewikiignore"), "docs/guide/\n").unwrap();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/lib.rs"),
        "//! Demo crate.\npub fn run() {}\n",
    )
    .unwrap();
    git(root, &["init", "-q", "-b", "main"]);
    commit_all(root, "first");
    sync(root, data);
    commit_all(root, "the wiki");
    dir
}

fn commit_all(root: &Path, message: &str) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", message]);
}

/// Bring the wiki of the project at `root` up to date, as `sync_wiki` does.
fn sync(root: &Path, data: &Path) {
    let update = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(root)
        .arg("update")
        .env("CODEWIKI_DATA_DIR", data)
        .env_remove("CODEWIKI_LLM")
        .env_remove("CODEWIKI_EMBED")
        .output()
        .unwrap();
    assert!(
        update.status.success(),
        "{}",
        String::from_utf8_lossy(&update.stderr)
    );
}

/// Commit a change to the code of the project at `root`.
fn change_code(root: &Path, text: &str) {
    std::fs::write(root.join("src/lib.rs"), text).unwrap();
    commit_all(root, "code");
}

/// Run the hook at the end of a turn in `dir`, and give what it printed.
fn turn_end(dir: &Path, data: &Path, stdin: &str) -> String {
    let output = hook_with_stdin(dir, data, &["hook", "stop"], stdin);
    assert!(output.status.success());
    stdout(&output)
}

/// The order of the hook, read as Claude Code reads it.
fn order(text: &str) -> String {
    let answer: serde_json::Value = serde_json::from_str(text.trim())
        .unwrap_or_else(|e| panic!("the hook printed no JSON ({e}): {text}"));
    assert_eq!(answer["decision"], "block", "{text}");
    answer["reason"].as_str().expect("a reason").to_string()
}

/// The files git sees changed or new in the project at `root`.
fn changed(root: &Path) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["status", "--porcelain"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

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
