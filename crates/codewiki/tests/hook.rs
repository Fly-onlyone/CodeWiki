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

/// Run `codewiki hook tool-use` as Claude Code does for a session that started
/// in `project`, with `input` on stdin; the answer is what it printed.
fn tool_use(project: &Path, data: &Path, input: &serde_json::Value) -> String {
    tool_use_as(project, data, &input.to_string(), &["hook", "tool-use"])
}

fn tool_use_as(project: &Path, data: &Path, stdin: &str, args: &[&str]) -> String {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(project)
        .args(args)
        .env("CODEWIKI_DATA_DIR", data)
        .env("CLAUDE_PROJECT_DIR", project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the codewiki binary runs");
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{args:?}");
    assert!(output.stderr.is_empty(), "{}", stderr(&output));
    stdout(&output)
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The input of a tool call made in `cwd` on `tool_input`.
fn call(session: &str, cwd: &Path, tool: &str, tool_input: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "session_id": session,
        "cwd": cwd,
        "permission_mode": "default",
        "hook_event_name": "PreToolUse",
        "tool_name": tool,
        "tool_input": tool_input,
    })
}

/// A read of `file` in a session that works in `cwd`.
fn read_of(session: &str, cwd: &Path, file: &Path) -> serde_json::Value {
    call(
        session,
        cwd,
        "Read",
        serde_json::json!({ "file_path": file }),
    )
}

/// The text a hook before a tool call adds to the agent's context.
fn context(answer: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(answer).expect(answer);
    assert_eq!(value["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    assert_eq!(value.as_object().unwrap().len(), 1, "no decision: {answer}");
    value["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .expect(answer)
        .to_string()
}

#[test]
fn a_file_in_another_project_with_a_wiki_briefs_once() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let other = project_with_wiki(data.path());
    let file = other.path().join("src/lib.rs");
    let input = read_of("s1", session.path(), &file);
    let first = context(&tool_use(session.path(), data.path(), &input));
    println!("{first}");
    let root = other.path().canonicalize().unwrap();
    let root = root.to_string_lossy();
    let root = root.trim_start_matches(r"\\?\");
    assert!(
        first.contains("another project than this session's"),
        "{first}"
    );
    assert!(first.contains(&format!("`{root}`")), "{first}");
    assert!(
        first.contains("maintained wiki of") && first.contains("Pending proposals: 0."),
        "{first}"
    );
    assert!(
        first.contains(&format!("`repo` set to `{root}`"))
            && first.contains("`get_overview`")
            && first.contains("`get_context`"),
        "{first}"
    );
    // Facts, never an order: this project is not the session's.
    for order in ["note-writer", "auto explaining", "Call them before"] {
        assert!(!first.contains(order), "{order}: {first}");
    }
    assert!(first.chars().count() < 10_000);
    // The same call, another file of that project, and a search in it: silent.
    assert_eq!(tool_use(session.path(), data.path(), &input), "");
    let search = call(
        "s1",
        session.path(),
        "Grep",
        serde_json::json!({ "pattern": "run", "path": other.path() }),
    );
    assert_eq!(tool_use(session.path(), data.path(), &search), "");
    // Another session of the same agent is briefed again.
    let again = read_of("s2", session.path(), &file);
    assert!(tool_use(session.path(), data.path(), &again).contains("PreToolUse"));
    assert!(
        !other
            .path()
            .join("obsidian/.codewiki/hook-briefed")
            .exists(),
        "a hook writes nothing in a repository"
    );
}

#[test]
fn a_session_with_no_wiki_of_its_own_is_told_too() {
    let data = tempfile::tempdir().unwrap();
    let session = tempfile::tempdir().unwrap();
    let other = project_with_wiki(data.path());
    let input = read_of("s1", session.path(), &other.path().join("Cargo.toml"));
    let answer = tool_use(session.path(), data.path(), &input);
    assert!(
        context(&answer).contains("another project than this session's"),
        "{answer}"
    );
}

#[test]
fn a_file_in_the_sessions_own_project_is_silent() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    for file in ["src/lib.rs", "Cargo.toml", "src/not-made-yet/new.rs"] {
        let input = read_of("s1", session.path(), &session.path().join(file));
        assert_eq!(tool_use(session.path(), data.path(), &input), "", "{file}");
    }
    // From a subfolder, with a relative path.
    let input = call(
        "s1",
        &session.path().join("src"),
        "Edit",
        serde_json::json!({ "file_path": "lib.rs" }),
    );
    assert_eq!(tool_use(session.path(), data.path(), &input), "");
    // Nothing was judged, so nothing was kept.
    assert!(!data.path().join("hook-briefed").exists());
}

#[test]
fn a_folder_without_a_wiki_is_silent() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let bare = tempfile::tempdir().unwrap();
    std::fs::write(bare.path().join("a.txt"), "x").unwrap();
    let input = read_of("s1", session.path(), &bare.path().join("a.txt"));
    assert_eq!(tool_use(session.path(), data.path(), &input), "");
}

#[test]
fn a_kept_folder_is_silent() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let other = project_with_wiki(data.path());
    close_folders(data.path(), &[other.path()]);
    let input = read_of("s1", session.path(), &other.path().join("src/lib.rs"));
    assert_eq!(tool_use(session.path(), data.path(), &input), "");
    // A session in a kept folder is told nothing either.
    let free = project_with_wiki(data.path());
    close_folders(data.path(), &[session.path()]);
    let input = read_of("s1", session.path(), &free.path().join("src/lib.rs"));
    assert_eq!(tool_use(session.path(), data.path(), &input), "");
    // And a list that cannot be read.
    std::fs::write(data.path().join("agents-off.json"), "{ nope").unwrap();
    assert_eq!(tool_use(free.path(), data.path(), &input), "");
}

#[test]
fn a_subagent_is_briefed_apart_from_the_main_agent() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let other = project_with_wiki(data.path());
    let file = other.path().join("src/lib.rs");
    let main = read_of("s1", session.path(), &file);
    let mut sub = main.clone();
    sub["agent_id"] = "agent-1".into();
    sub["agent_type"] = "Explore".into();
    let mut sub2 = sub.clone();
    sub2["agent_id"] = "agent-2".into();
    let run = |input: &serde_json::Value| tool_use(session.path(), data.path(), input);
    assert!(run(&main).contains("PreToolUse"));
    // The main agent was briefed; its subagent has a context of its own.
    assert!(run(&sub).contains("PreToolUse"));
    assert!(run(&sub2).contains("PreToolUse"));
    for input in [&main, &sub, &sub2] {
        assert_eq!(run(input), "");
    }
}

#[test]
fn a_shell_tool_with_no_path_works_where_it_runs() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let other = project_with_wiki(data.path());
    // The command is not read: only the folder it runs in.
    let into_session = call(
        "s1",
        other.path(),
        "Bash",
        serde_json::json!({ "command": format!("cat {}/Cargo.toml", session.path().display()) }),
    );
    let answer = tool_use(session.path(), data.path(), &into_session);
    assert!(
        context(&answer).contains("another project than this session's"),
        "{answer}"
    );
    // A search with no path, in a subfolder of the session's project.
    let own = call(
        "s2",
        &session.path().join("src"),
        "Glob",
        serde_json::json!({ "pattern": "*.rs" }),
    );
    assert_eq!(tool_use(session.path(), data.path(), &own), "");
    let shell = call(
        "s2",
        &other.path().join("src"),
        "PowerShell",
        serde_json::json!({ "command": "Get-ChildItem" }),
    );
    assert!(tool_use(session.path(), data.path(), &shell).contains("PreToolUse"));
}

#[test]
fn input_that_is_no_tool_call_is_silent() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    for stdin in [
        "",
        "not json",
        "{ \"session_id\": ",
        "[]",
        "\"text\"",
        "{}",
        // No session to remember a briefing for.
        r#"{"cwd":"C:\\","tool_input":{}}"#,
    ] {
        let answer = tool_use_as(session.path(), data.path(), stdin, &["hook", "tool-use"]);
        assert_eq!(answer, "", "{stdin}");
    }
    // The other host is not asked, and a wrong flag still exits quietly.
    let other = project_with_wiki(data.path());
    let input = read_of("s1", session.path(), &other.path().join("src/lib.rs")).to_string();
    for args in [
        &["hook", "tool-use", "--agent", "codex"][..],
        &["hook", "tool-use", "--agent", "bogus"],
        &["hook", "tool-use", "--unknown-flag"],
    ] {
        assert_eq!(
            tool_use_as(session.path(), data.path(), &input, args),
            "",
            "{args:?}"
        );
    }
    // A state that cannot be kept says nothing, or every call would repeat it.
    std::fs::write(data.path().join("hook-briefed"), "a file, not a folder").unwrap();
    assert_eq!(
        tool_use_as(session.path(), data.path(), &input, &["hook", "tool-use"]),
        ""
    );
}

#[test]
fn a_linked_worktree_of_another_project_is_silent() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let other = project_with_wiki(data.path());
    git(other.path(), &["init", "-q", "-b", "main"]);
    git(other.path(), &["add", "-A", "-f"]);
    git(other.path(), &["commit", "-q", "-m", "first"]);
    let holder = tempfile::tempdir().unwrap();
    let linked = holder.path().join("linked");
    git(
        other.path(),
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    let input = read_of("s1", session.path(), &linked.join("src/lib.rs"));
    assert_eq!(tool_use(session.path(), data.path(), &input), "");
    // The checkout it was made from is a project.
    let input = read_of("s1", session.path(), &other.path().join("src/lib.rs"));
    assert!(tool_use(session.path(), data.path(), &input).contains("PreToolUse"));
}

#[test]
fn a_session_in_a_linked_worktree_is_not_told_about_its_main_checkout() {
    let data = tempfile::tempdir().unwrap();
    let main = project_with_wiki(data.path());
    git(main.path(), &["init", "-q", "-b", "main"]);
    git(main.path(), &["add", "-A", "-f"]);
    git(main.path(), &["commit", "-q", "-m", "first"]);
    let holder = tempfile::tempdir().unwrap();
    let linked = holder.path().join("linked");
    git(
        main.path(),
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    // The session works in the worktree and reads a file of the checkout it
    // was made from: the same repository.
    let input = read_of("s1", &linked, &main.path().join("src/lib.rs"));
    assert_eq!(tool_use(&linked, data.path(), &input), "");
    // Another repository is still another project.
    let other = project_with_wiki(data.path());
    let input = read_of("s1", &linked, &other.path().join("src/lib.rs"));
    assert!(tool_use(&linked, data.path(), &input).contains("PreToolUse"));
}

#[test]
fn a_vault_with_no_notes_is_no_wiki() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let empty = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(empty.path().join("obsidian/.codewiki")).unwrap();
    std::fs::write(empty.path().join("a.txt"), "x").unwrap();
    let input = read_of("s1", session.path(), &empty.path().join("a.txt"));
    assert_eq!(tool_use(session.path(), data.path(), &input), "");
}

#[test]
fn the_text_for_another_project_holds_no_order_to_sync_or_write() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let other = project_with_wiki(data.path());
    let input = read_of("s1", session.path(), &other.path().join("src/lib.rs"));
    let text = context(&tool_use(session.path(), data.path(), &input));
    for phrase in [
        "for files you changed",
        "write notes",
        "`sync_wiki`",
        "`list_waiting_notes`",
        "`get_note_brief`",
        "`submit_note`",
        "Call them",
    ] {
        assert!(!text.contains(phrase), "{phrase}: {text}");
    }
}

/// Run the hook with `stdin` and say whether all of it was taken.
fn tool_use_writing(project: &Path, data: &Path, stdin: Vec<u8>) -> (String, bool) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_codewiki"))
        .current_dir(project)
        .args(["hook", "tool-use"])
        .env("CODEWIKI_DATA_DIR", data)
        .env("CLAUDE_PROJECT_DIR", project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the codewiki binary runs");
    let mut pipe = child.stdin.take().unwrap();
    // A writer of its own, as a host has: the hook may answer before the end.
    let writer = std::thread::spawn(move || pipe.write_all(&stdin).is_ok());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    (stdout(&output), writer.join().unwrap())
}

#[test]
fn a_write_with_a_long_text_is_briefed_and_one_beyond_the_cap_is_silent() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let other = project_with_wiki(data.path());
    let file = other.path().join("src/new.rs");
    let write = |len: usize, id: &str| {
        let input = call(
            id,
            session.path(),
            "Write",
            serde_json::json!({ "file_path": file, "content": "x".repeat(len) }),
        );
        input.to_string().into_bytes()
    };
    // Over the 64 KiB the other hooks read.
    let (answer, taken) = tool_use_writing(session.path(), data.path(), write(100 * 1024, "s1"));
    assert!(taken && answer.contains("PreToolUse"), "{answer}");
    // Over the cap: nothing said, and the host could still write all of it.
    let (answer, taken) =
        tool_use_writing(session.path(), data.path(), write(9 * 1024 * 1024, "s2"));
    assert_eq!(answer, "");
    assert!(taken, "the hook reads the input to its end");
}

#[test]
fn a_path_on_another_machine_is_never_looked_up() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let started = std::time::Instant::now();
    for tool_input in [
        serde_json::json!({ "file_path": r"\\unreachable-host\share\a.rs" }),
        serde_json::json!({ "path": "//unreachable-host/share" }),
        serde_json::json!({ "file_path": r"\\?\UNC\unreachable-host\share\a.rs" }),
        serde_json::json!({ "command": "dir" }),
    ] {
        let cwd = if tool_input.get("command").is_some() {
            std::path::PathBuf::from(r"\\unreachable-host\share")
        } else {
            session.path().to_path_buf()
        };
        let input = call("s1", &cwd, "Read", tool_input);
        assert_eq!(tool_use(session.path(), data.path(), &input), "");
    }
    assert!(started.elapsed() < std::time::Duration::from_secs(4));
}
