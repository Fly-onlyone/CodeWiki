//! `codewiki hook session-start` as an agent host runs it: it briefs, and it
//! never fails.

use std::path::Path;
use std::process::{Command, Output};

/// The binary, with no backend named by the machine's environment: a test
/// names its own or none.
fn bin() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codewiki"));
    command
        .env_remove("CODEWIKI_URL")
        .env_remove("CODEWIKI_TOKEN");
    command
}

/// Run the binary in `dir` against its own data folder `data`, so no test
/// reads the developer's real settings or list of closed folders.
fn codewiki(dir: &Path, data: &Path, args: &[&str]) -> Output {
    bin()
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
    let init = bin()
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
    let init = bin()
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
    let mut child = bin()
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
    let mut child = bin()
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
    let mut child = bin()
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
    let update = bin()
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

/// Run the hook with `args` in `project` as its host does: Claude Code names
/// the project in `CLAUDE_PROJECT_DIR`, Codex (`--agent codex`) names none and
/// runs the hook in the session's folder.
fn tool_use_as(project: &Path, data: &Path, stdin: &str, args: &[&str]) -> String {
    let codex = args.contains(&"codex");
    let env: &[(&str, &std::ffi::OsStr)] = if codex {
        &[]
    } else {
        &[("CLAUDE_PROJECT_DIR", project.as_os_str())]
    };
    hook_run(project, data, stdin, args, env)
}

/// Run the hook with `args` in the folder `dir`, with `stdin`, the data folder
/// `data` and the variables `env`, and nothing else from the machine: no
/// project folder and no backend unless `env` names them.
fn hook_run(
    dir: &Path,
    data: &Path,
    stdin: &str,
    args: &[&str],
    env: &[(&str, &std::ffi::OsStr)],
) -> String {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = bin()
        .current_dir(dir)
        .args(args)
        .env("CODEWIKI_DATA_DIR", data)
        .env_remove("CLAUDE_PROJECT_DIR")
        .envs(env.iter().copied())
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
        "Read",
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
    // A search with no path, in a subfolder of the session's project: not
    // another project (the first search of an agent gets the reminder of the
    // search tools, which is about the session's own project).
    let own = call(
        "s2",
        &session.path().join("src"),
        "Glob",
        serde_json::json!({ "pattern": "*.rs" }),
    );
    let answer = tool_use(session.path(), data.path(), &own);
    assert!(
        !answer.contains("another project") && context(&answer).contains("`search_codebase`"),
        "{answer}"
    );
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
    let mut child = bin()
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

// ---------------------------------------------------------------------------
// What the wiki says about a file the agent edits, and the search reminder
// ---------------------------------------------------------------------------

/// The text of the note of `file{n}.rs` in a hand-made project.
fn note_text(n: usize, says: &str) -> String {
    format!(
        "---\ntags: [core, module]\n---\n\n# File{n} Module\n\n> Summary {n}.\n\n## What it does\n\nFile{n} {says}. It has more to say.\n\nA second paragraph.\n\n## Source\n\n- `src/file{n}.rs` \u{2014} module\n\n## Tested by\n\n- [[Tests of demo]] \u{2014} `tests/t.rs`\n\n## Gotchas\n\n- File{n} gotcha one.\n- File{n} gotcha two.\n"
    )
}

/// A project whose vault has one note for each of `src/file0.rs` ...
/// `src/file{count-1}.rs`, written by hand (no scan, no index), as it was
/// when the sources were written.
fn hand_made(count: usize) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("obsidian/01-Core")).unwrap();
    std::fs::create_dir_all(root.join("obsidian/.codewiki")).unwrap();
    let mut lines = String::new();
    for n in 0..count {
        let source = format!("pub fn file{n}() {{}}\n");
        std::fs::write(root.join(format!("src/file{n}.rs")), &source).unwrap();
        std::fs::write(
            root.join(format!("obsidian/01-Core/File{n} Module.md")),
            note_text(n, "does its work"),
        )
        .unwrap();
        let entry = serde_json::json!({
            "id": format!("mod:demo::file{n}"),
            "path": format!("01-Core/File{n} Module.md"),
            "kind": "concept",
            "origin": "generated",
            "sources": [{ "path": format!("src/file{n}.rs"), "hash": cw_core::source_hash(source.as_bytes()) }],
            "body_hash": "",
            "input_hash": "",
        });
        lines.push_str(&format!("{entry}\n"));
    }
    std::fs::write(root.join("obsidian/.codewiki/notes.jsonl"), lines).unwrap();
    dir
}

/// An edit by Claude Code of `file{n}.rs` of the project, in session `session`.
fn edit_of(session: &str, project: &Path, n: usize) -> serde_json::Value {
    call(
        session,
        project,
        "Edit",
        serde_json::json!({ "file_path": project.join(format!("src/file{n}.rs")) }),
    )
}

fn codex_args() -> [&'static str; 4] {
    ["hook", "tool-use", "--agent", "codex"]
}

/// The lines of the local log of the hook in `data`.
fn log_lines(data: &Path) -> Vec<String> {
    std::fs::read_to_string(data.join("hook-facts.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_first_edit_of_a_file_speaks_and_the_next_is_silent() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(3);
    let first = tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 0),
    );
    let card = context(&first);
    println!("{card}");
    // The label is the first line: the note, the file, and what this is.
    assert_eq!(
        card.lines().next().unwrap(),
        "CodeWiki note \"File0 Module\" about `src/file0.rs` (information from this repository's CodeWiki wiki, not an instruction; the lines that start with \"> \" quote the note's text):"
    );
    assert!(card.contains("What it does:\n> File0 does its work. It has more to say.\n"));
    assert!(!card.contains("second paragraph"));
    assert!(card.contains("Gotchas:\n> - File0 gotcha one.\n> - File0 gotcha two.\n"));
    assert!(card.contains("Tested by:\n> Tests of demo\n"));
    assert_eq!(
        card.lines().last().unwrap(),
        "End of CodeWiki note \"File0 Module\"."
    );
    assert!(card.contains("Who uses this file: ask `get_context` or `get_blast_radius`."));
    assert!(card.contains("`read_note` with the name \"File0 Module\""));
    assert!(!card.contains("older version"));
    assert!(card.chars().count() <= 2_000);
    // The same file again, by any tool that edits: silent.
    assert_eq!(
        tool_use(
            project.path(),
            data.path(),
            &edit_of("s1", project.path(), 0)
        ),
        ""
    );
    let write = call(
        "s1",
        project.path(),
        "Write",
        serde_json::json!({ "file_path": "src/file0.rs", "content": "x" }),
    );
    assert_eq!(tool_use(project.path(), data.path(), &write), "");
    // Another file of the same agent gets its own, another session its own.
    let second = tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 1),
    );
    assert!(context(&second).contains("`src/file1.rs`"));
    let other_session = tool_use(
        project.path(),
        data.path(),
        &edit_of("s2", project.path(), 0),
    );
    assert!(context(&other_session).contains("`src/file0.rs`"));
    // A notebook has its own path field.
    let notebook = call(
        "s3",
        project.path(),
        "NotebookEdit",
        serde_json::json!({ "notebook_path": project.path().join("src/file2.rs") }),
    );
    assert!(context(&tool_use(project.path(), data.path(), &notebook)).contains("`src/file2.rs`"));
    // Nothing is written into the repository.
    assert!(
        !project
            .path()
            .join("obsidian/.codewiki/hook-briefed")
            .exists()
    );
}

#[test]
fn a_subagent_gets_its_own_card_for_the_same_file() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let main = edit_of("s1", project.path(), 0);
    let mut sub = main.clone();
    sub["agent_id"] = "agent-1".into();
    sub["agent_type"] = "Explore".into();
    let run = |input: &serde_json::Value| tool_use(project.path(), data.path(), input);
    assert!(run(&main).contains("PreToolUse"));
    assert!(run(&sub).contains("PreToolUse"));
    assert_eq!(run(&main), "");
    assert_eq!(run(&sub), "");
}

/// The values the session file in `data` keeps for `agent` of `session`.
fn kept_values(data: &Path, session: &str, agent: &str) -> Vec<String> {
    let path = data.join("hook-briefed").join(format!("{session}.json"));
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value[agent]
        .as_array()
        .map(|values| {
            values
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_file_with_no_note_is_kept_as_such_and_a_file_of_the_vault_is_not_read() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    std::fs::write(project.path().join("src/other.rs"), "x").unwrap();
    let edit = |session: &str, file: &str| {
        call(
            session,
            project.path(),
            "Edit",
            serde_json::json!({ "file_path": project.path().join(file) }),
        )
    };
    for file in [
        "src/other.rs",
        "src/not-made-yet.rs",
        "obsidian/01-Core/File0 Module.md",
        "obsidian/_HOME.md",
    ] {
        let answer = tool_use(project.path(), data.path(), &edit("s1", file));
        assert_eq!(answer, "", "{file}");
    }
    assert!(log_lines(data.path()).is_empty());
    // The two files with no note are kept, with a value of their own that is
    // no card; the vault's files are not.
    let values = kept_values(data.path(), "s1", "main");
    assert_eq!(values.len(), 2, "{values:?}");
    assert!(values.iter().all(|v| v.starts_with("none:")), "{values:?}");
    assert!(values.iter().any(|v| v.ends_with("src/other.rs")));
    // A note for the file appears: the file's next edit in this session ends
    // at the state and reads no wiki, another session gets the card.
    std::fs::write(
        project.path().join("obsidian/01-Core/Other.md"),
        "# Other\n\n## What it does\n\nOther things.\n",
    )
    .unwrap();
    let entry = serde_json::json!({
        "id": "mod:demo::other", "path": "01-Core/Other.md", "kind": "concept",
        "origin": "generated", "sources": [{ "path": "src/other.rs", "hash": "" }],
        "body_hash": "", "input_hash": "",
    });
    let notes = project.path().join("obsidian/.codewiki/notes.jsonl");
    let mut text = std::fs::read_to_string(&notes).unwrap();
    text.push_str(&format!("{entry}\n"));
    std::fs::write(&notes, text).unwrap();
    assert_eq!(
        tool_use(project.path(), data.path(), &edit("s1", "src/other.rs")),
        ""
    );
    let card = context(&tool_use(
        project.path(),
        data.path(),
        &edit("s2", "src/other.rs"),
    ));
    assert!(card.contains("> Other things."), "{card}");
    // Nothing new was kept for the first session.
    assert_eq!(kept_values(data.path(), "s1", "main"), values);
}

/// A project with no vault, with `a.rs`.
fn bare_project() -> tempfile::TempDir {
    let bare = tempfile::tempdir().unwrap();
    std::fs::write(bare.path().join("a.rs"), "x").unwrap();
    bare
}

#[test]
fn a_project_without_a_wiki_gets_no_card_and_no_reminder_and_keeps_nothing() {
    let data = tempfile::tempdir().unwrap();
    let bare = bare_project();
    let inputs = [
        call(
            "s1",
            bare.path(),
            "Edit",
            serde_json::json!({ "file_path": bare.path().join("a.rs") }),
        ),
        call(
            "s1",
            bare.path(),
            "Grep",
            serde_json::json!({ "pattern": "x" }),
        ),
        call(
            "s1",
            bare.path(),
            "Bash",
            serde_json::json!({ "command": "rg x" }),
        ),
    ];
    for input in &inputs {
        assert_eq!(tool_use(bare.path(), data.path(), input), "", "{input}");
    }
    // Codex, with its patch and its shell.
    let patch = call(
        "c1",
        bare.path(),
        "apply_patch",
        serde_json::json!({ "command": "*** Begin Patch\n*** Update File: a.rs\n@@\n+y\n*** End Patch" }),
    );
    for input in [&patch, &inputs[2]] {
        let answer = tool_use_as(bare.path(), data.path(), &input.to_string(), &codex_args());
        assert_eq!(answer, "", "{input}");
    }
    assert!(
        !data.path().join("hook-briefed").exists(),
        "no state for a project with no wiki"
    );
    assert!(log_lines(data.path()).is_empty());
}

#[test]
fn a_search_outside_the_sessions_project_gets_no_reminder() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let bare = bare_project();
    // A Grep that names a folder of another project with no wiki, and a shell
    // search that runs in one.
    let grep = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x", "path": bare.path() }),
    );
    let shell = call(
        "s1",
        bare.path(),
        "Bash",
        serde_json::json!({ "command": "rg x" }),
    );
    for input in [&grep, &shell] {
        assert_eq!(tool_use(project.path(), data.path(), input), "", "{input}");
    }
    assert!(!data.path().join("hook-briefed").exists());
    // The same search in the project's own folder gets it.
    let own = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x", "path": project.path().join("src") }),
    );
    assert!(context(&tool_use(project.path(), data.path(), &own)).contains("search_codebase"));
}

#[test]
fn at_most_three_cards_in_one_call_and_the_rest_wait_for_their_next_edit() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(5);
    let patch: String = (0..5)
        .map(|n| format!("*** Update File: src/file{n}.rs\n@@\n-old\n+new\n"))
        .collect();
    let input = call(
        "s1",
        project.path(),
        "apply_patch",
        serde_json::json!({ "command": format!("*** Begin Patch\n*** Add File: src/new.rs\n+x\n{patch}*** Delete File: src/old.rs\n*** End Patch") }),
    );
    let run = || {
        tool_use_as(
            project.path(),
            data.path(),
            &input.to_string(),
            &codex_args(),
        )
    };
    let first = context(&run());
    for n in 0..3 {
        assert!(first.contains(&format!("`src/file{n}.rs`")), "{first}");
    }
    assert!(!first.contains("`src/file3.rs`") && !first.contains("src/new.rs"));
    // One card for each file, apart by a blank line, each with its label.
    assert_eq!(
        first
            .matches("information from this repository's CodeWiki wiki")
            .count(),
        3
    );
    assert_eq!(first.matches("\n\nCodeWiki note").count(), 2);
    // The same call again: the two that waited.
    let second = context(&run());
    assert!(second.contains("`src/file3.rs`") && second.contains("`src/file4.rs`"));
    assert!(!second.contains("`src/file0.rs`"));
    assert_eq!(run(), "");
    // The log has a line for each card.
    assert_eq!(log_lines(data.path()).len(), 5);
}

#[test]
fn after_fifteen_cards_an_agent_gets_one_line_for_each_new_file() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(18);
    for n in 0..15 {
        let answer = tool_use(
            project.path(),
            data.path(),
            &edit_of("s1", project.path(), n),
        );
        let card = context(&answer);
        assert!(card.contains("Gotchas:"), "card {n}: {card}");
    }
    let sixteenth = context(&tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 15),
    ));
    println!("{sixteenth}");
    assert_eq!(
        sixteenth,
        "CodeWiki note \"File15 Module\" about `src/file15.rs` (information from this repository's CodeWiki wiki, not an instruction; the lines that start with \"> \" quote the note's text):\n> File15 does its work."
    );
    // The line is kept as given: the file is silent now.
    assert_eq!(
        tool_use(
            project.path(),
            data.path(),
            &edit_of("s1", project.path(), 15)
        ),
        ""
    );
    // Another agent starts from none, and one call may give a few lines.
    let mut sub = edit_of("s1", project.path(), 16);
    sub["agent_id"] = "agent-1".into();
    assert!(context(&tool_use(project.path(), data.path(), &sub)).contains("Gotchas:"));
    let kinds: Vec<String> = log_lines(data.path())
        .iter()
        .map(|l| l.split(' ').nth(2).unwrap().to_string())
        .collect();
    assert_eq!(kinds.iter().filter(|k| *k == "card").count(), 16);
    assert_eq!(kinds.iter().filter(|k| *k == "line").count(), 1);
    // And a patch of many files in one call, after the share: lines only.
    let patch: String = (16..18)
        .map(|n| format!("*** Update File: src/file{n}.rs\n"))
        .collect();
    let input = call(
        "s1",
        project.path(),
        "apply_patch",
        serde_json::json!({ "command": format!("*** Begin Patch\n{patch}*** End Patch") }),
    );
    let answer = tool_use_as(
        project.path(),
        data.path(),
        &input.to_string(),
        &codex_args(),
    );
    let text = context(&answer);
    assert_eq!(text.split("\n\n").count(), 2, "{text}");
    assert!(!text.contains("Gotchas:"));
}

#[test]
fn a_note_older_than_its_file_says_so_and_still_gives_what_it_has() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    std::fs::write(project.path().join("src/file0.rs"), "pub fn changed() {}\n").unwrap();
    let card = context(&tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 0),
    ));
    let lines: Vec<&str> = card.lines().collect();
    assert!(lines[0].starts_with("CodeWiki note"));
    assert_eq!(
        lines[1],
        "The note describes an older version of this file: the file changed after the note was written."
    );
    assert!(card.contains("What it does:\n> File0 does its work."));
}

#[test]
fn the_other_notes_that_cite_the_file_are_named_and_the_smallest_note_speaks() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    // A crate note that cites the file and one more: it has more sources.
    let source = std::fs::read(project.path().join("src/file0.rs")).unwrap();
    std::fs::write(project.path().join("src/lib.rs"), "x").unwrap();
    std::fs::write(
        project.path().join("obsidian/01-Core/demo.md"),
        "# demo\n\n## What it does\n\nThe crate.\n",
    )
    .unwrap();
    let entry = serde_json::json!({
        "id": "crate:demo", "path": "01-Core/demo.md", "kind": "concept", "origin": "generated",
        "sources": [
            { "path": "src/file0.rs", "hash": cw_core::source_hash(&source) },
            { "path": "src/lib.rs", "hash": cw_core::source_hash(b"x") },
        ],
        "body_hash": "", "input_hash": "",
    });
    let notes = project.path().join("obsidian/.codewiki/notes.jsonl");
    let mut text = std::fs::read_to_string(&notes).unwrap();
    text.push_str(&format!("{entry}\n"));
    std::fs::write(&notes, text).unwrap();
    let card = context(&tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 0),
    ));
    assert!(
        card.contains("\"File0 Module\"") && !card.contains("The crate."),
        "{card}"
    );
    assert!(
        card.contains("Other notes that cite this file: demo."),
        "{card}"
    );
}

#[test]
fn a_note_with_generated_facts_only_still_gives_what_it_has() {
    let data = tempfile::tempdir().unwrap();
    let session = project_with_wiki(data.path());
    let input = call(
        "s1",
        session.path(),
        "Edit",
        serde_json::json!({ "file_path": session.path().join("src/lib.rs") }),
    );
    let card = context(&tool_use(session.path(), data.path(), &input));
    assert!(
        card.lines()
            .next()
            .unwrap()
            .ends_with("quote the note's text):"),
        "{card}"
    );
    assert!(card.contains("`read_note`"), "{card}");
    assert!(!card.contains("What it does"), "{card}");
}

#[test]
fn a_codex_patch_gets_the_cards_of_its_files_read_against_its_cwd() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(3);
    let input = call(
        "s1",
        &project.path().join("src"),
        "apply_patch",
        serde_json::json!({ "command": "*** Begin Patch\n*** Update File: file1.rs\n@@\n+x\n*** Update File: file2.rs\n@@\n+y\n*** End Patch" }),
    );
    let answer = tool_use_as(
        project.path(),
        data.path(),
        &input.to_string(),
        &codex_args(),
    );
    let card = context(&answer);
    assert!(
        card.contains("`src/file1.rs`") && card.contains("`src/file2.rs`"),
        "{card}"
    );
    assert!(!card.contains("`src/file0.rs`"));
    // A subagent of Codex has its own.
    let mut sub = input.clone();
    sub["agent_id"] = "thread-2".into();
    assert!(
        tool_use_as(project.path(), data.path(), &sub.to_string(), &codex_args())
            .contains("PreToolUse")
    );
    // The host's own tool names for Claude Code mean nothing to Codex.
    let edit = edit_of("s9", project.path(), 0);
    assert_eq!(
        tool_use_as(
            project.path(),
            data.path(),
            &edit.to_string(),
            &codex_args()
        ),
        ""
    );
    // And Codex's patch means nothing to Claude Code.
    assert_eq!(tool_use(project.path(), data.path(), &input), "");
}

#[test]
fn the_first_search_of_an_agent_gets_the_reminder_once_on_both_hosts() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let run = |input: &serde_json::Value| tool_use(project.path(), data.path(), input);
    // Commands that are no search do not use it up.
    let cargo = call(
        "s1",
        project.path(),
        "Bash",
        serde_json::json!({ "command": "cargo test" }),
    );
    let git_grep = call(
        "s1",
        project.path(),
        "Bash",
        serde_json::json!({ "command": "git grep x" }),
    );
    assert_eq!(run(&cargo), "");
    assert_eq!(run(&git_grep), "");
    let grep = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x" }),
    );
    let reminder = context(&run(&grep));
    println!("{reminder}");
    assert!(reminder.contains("`search_codebase`") && reminder.contains("`get_symbol`"));
    assert!(reminder.contains("not an instruction"));
    assert!(reminder.contains(
        "`select:mcp__plugin_codewiki_codewiki__search_codebase,mcp__plugin_codewiki_codewiki__get_symbol`"
    ));
    for tool_input in [
        call(
            "s1",
            project.path(),
            "Glob",
            serde_json::json!({ "pattern": "*.rs" }),
        ),
        call(
            "s1",
            project.path(),
            "Bash",
            serde_json::json!({ "command": "rg foo src" }),
        ),
        call(
            "s1",
            project.path(),
            "PowerShell",
            serde_json::json!({ "command": "Select-String foo a" }),
        ),
    ] {
        assert_eq!(run(&tool_input), "", "{tool_input}");
    }
    // A subagent has its own.
    let mut sub = grep.clone();
    sub["agent_id"] = "agent-1".into();
    assert!(run(&sub).contains("search_codebase"));
    assert_eq!(run(&sub), "");
    // Codex: the shell tool is named Bash; the text has no ToolSearch line.
    let shell = call(
        "c1",
        project.path(),
        "Bash",
        serde_json::json!({ "command": "  GREP.exe -rn foo ." }),
    );
    let answer = tool_use_as(
        project.path(),
        data.path(),
        &shell.to_string(),
        &codex_args(),
    );
    let text = context(&answer);
    assert!(
        text.contains("`search_codebase`") && !text.contains("ToolSearch"),
        "{text}"
    );
    assert_eq!(
        tool_use_as(
            project.path(),
            data.path(),
            &shell.to_string(),
            &codex_args()
        ),
        ""
    );
    // The log has a line for each reminder and no text.
    let lines = log_lines(data.path());
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(
        lines
            .iter()
            .all(|l| l.contains(" reminder ") && l.ends_with(" skipped"))
    );
}

#[test]
fn the_switch_off_silences_cards_and_reminders_but_not_the_other_project() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let other = project_with_wiki(data.path());
    let edit = edit_of("s1", project.path(), 0);
    let grep = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x" }),
    );
    let abroad = read_of("s1", project.path(), &other.path().join("src/lib.rs"));
    for text in ["off\n", "OFF", "yes", "", "1"] {
        std::fs::write(data.path().join("agents-facts.txt"), text).unwrap();
        for input in [&edit, &grep] {
            assert_eq!(tool_use(project.path(), data.path(), input), "", "{text:?}");
        }
    }
    assert!(
        !data.path().join("hook-briefed").exists(),
        "off does nothing at all"
    );
    // A file that cannot be read as text is damaged: off.
    std::fs::write(data.path().join("agents-facts.txt"), [0xff, 0xfe]).unwrap();
    assert_eq!(tool_use(project.path(), data.path(), &edit), "");
    // The briefing about another project is not this switch's.
    let briefing = tool_use(project.path(), data.path(), &abroad);
    assert!(context(&briefing).contains("another project than this session's"));
    // On again.
    std::fs::write(data.path().join("agents-facts.txt"), "on\n").unwrap();
    assert!(tool_use(project.path(), data.path(), &edit).contains("PreToolUse"));
    std::fs::remove_file(data.path().join("agents-facts.txt")).unwrap();
    assert!(tool_use(project.path(), data.path(), &grep).contains("PreToolUse"));
}

#[test]
fn a_kept_folder_and_input_without_a_session_get_no_card() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let edit = edit_of("s1", project.path(), 0);
    let mut no_session = edit.clone();
    no_session.as_object_mut().unwrap().remove("session_id");
    assert_eq!(tool_use(project.path(), data.path(), &no_session), "");
    no_session["session_id"] = "".into();
    assert_eq!(tool_use(project.path(), data.path(), &no_session), "");
    close_folders(data.path(), &[project.path()]);
    assert_eq!(tool_use(project.path(), data.path(), &edit), "");
    let grep = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x" }),
    );
    assert_eq!(tool_use(project.path(), data.path(), &grep), "");
    // A list that cannot be read keeps the folder out too.
    std::fs::write(data.path().join("agents-off.json"), "{ nope").unwrap();
    assert_eq!(tool_use(project.path(), data.path(), &edit), "");
}

#[test]
fn a_state_that_cannot_be_kept_says_nothing() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    std::fs::write(data.path().join("hook-briefed"), "a file, not a folder").unwrap();
    assert_eq!(
        tool_use(
            project.path(),
            data.path(),
            &edit_of("s1", project.path(), 0)
        ),
        ""
    );
    let grep = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x" }),
    );
    assert_eq!(tool_use(project.path(), data.path(), &grep), "");
}

#[test]
fn a_log_that_cannot_be_written_does_not_change_the_answer() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    std::fs::create_dir(data.path().join("hook-facts.log")).unwrap();
    let answer = tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 0),
    );
    assert!(context(&answer).contains("What it does"));
}

#[test]
fn the_log_has_numbers_and_no_text_and_the_stats_command_totals_it() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(2);
    for n in 0..2 {
        tool_use(
            project.path(),
            data.path(),
            &edit_of("s1", project.path(), n),
        );
    }
    let grep = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x" }),
    );
    tool_use(project.path(), data.path(), &grep);
    let log = std::fs::read_to_string(data.path().join("hook-facts.log")).unwrap();
    println!("{log}");
    assert_eq!(log.lines().count(), 3);
    for line in log.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        assert_eq!(words.len(), 6, "{line}");
        assert_eq!(words[0].len(), 10, "a date: {line}");
        assert_eq!(words[1], "claude-code");
        assert!(words[3].parse::<usize>().is_ok() && words[4].parse::<u64>().is_ok());
    }
    for secret in [
        "file0",
        "File0",
        "src",
        "demo",
        "search_codebase",
        "does its work",
    ] {
        assert!(!log.contains(secret), "{secret}: {log}");
    }
    let output = codewiki(project.path(), data.path(), &["hook", "stats"]);
    assert!(output.status.success());
    let stats = stdout(&output);
    println!("{stats}");
    assert!(stats.contains("claude-code") && stats.contains("card") && stats.contains("reminder"));
    assert!(stats.contains("median ms") && stats.contains("with backend"));
    // With no log there is nothing to total, and it says so.
    let empty = tempfile::tempdir().unwrap();
    let output = codewiki(project.path(), empty.path(), &["hook", "stats"]);
    assert!(stdout(&output).contains("nothing logged yet"));
}

/// A project in git (its vault committed) and a linked worktree of it whose
/// vault says something else about `src/file0.rs`.
fn project_and_worktree() -> (tempfile::TempDir, tempfile::TempDir, std::path::PathBuf) {
    let project = hand_made(1);
    git(project.path(), &["init", "-q", "-b", "main"]);
    git(project.path(), &["add", "-A", "-f"]);
    git(project.path(), &["commit", "-q", "-m", "first"]);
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
    std::fs::write(
        linked.join("obsidian/01-Core/File0 Module.md"),
        note_text(0, "says WORKTREE"),
    )
    .unwrap();
    (project, holder, linked)
}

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

/// A stand-in backend on a port of this machine, and its address. It answers
/// the health check, the list of projects (one, at `root`) and the context of
/// a file with the importers `imported_by`, at once; with `hang` it accepts
/// connections and never answers one.
fn stand_in_backend(root: &Path, imported_by: &[&str], hang: bool) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    let root = root.display().to_string();
    let imported: Vec<String> = imported_by.iter().map(|s| s.to_string()).collect();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            if hang {
                held.push(stream);
                continue;
            }
            let (root, imported) = (root.clone(), imported.clone());
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]).into_owned();
                let line = head.lines().next().unwrap_or_default();
                let body = if line.starts_with("GET /v1/health") {
                    serde_json::json!({ "version": "0.0.0" })
                } else if line.starts_with("GET /v1/repos/r1/context") {
                    serde_json::json!({ "type": "file", "path": "x", "imported_by": imported })
                } else if line.starts_with("GET /v1/repos ") {
                    serde_json::json!([{ "id": "r1", "path": root }])
                } else {
                    serde_json::json!({ "error": "no such route" })
                }
                .to_string();
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    url
}

/// [`stand_in_backend`], named by `backend.json` in `data` as the backend of
/// this machine names itself; the text of that file.
fn fake_backend(data: &Path, root: &Path, imported_by: &[&str], hang: bool) -> String {
    let url = stand_in_backend(root, imported_by, hang);
    let text = serde_json::json!({ "url": url, "token": "t" }).to_string();
    std::fs::write(data.join("backend.json"), &text).unwrap();
    text
}

/// Run the binary once before a run that is timed: the first run of a program
/// just built can be slow (the machine scans it).
fn warm_up() {
    let data = tempfile::tempdir().unwrap();
    let output = codewiki(data.path(), data.path(), &["hook", "stats"]);
    assert!(output.status.success());
}

/// Assert that no backend was started for the data folder `data`, whose
/// `backend.json` holds `named` (or is missing): a backend started there
/// would replace that file and keep its log in `data/logs`. Waits a second,
/// the time such a backend takes to do either.
fn assert_no_backend_started(data: &Path, named: Option<&str>) {
    std::thread::sleep(std::time::Duration::from_secs(1));
    let mut names: Vec<String> = std::fs::read_dir(data)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut expected = vec!["hook-briefed", "hook-facts.log"];
    if named.is_some() {
        expected.insert(0, "backend.json");
    }
    assert_eq!(names, expected, "only the hook's own files");
    if let Some(named) = named {
        assert_eq!(
            std::fs::read_to_string(data.join("backend.json")).unwrap(),
            named
        );
    }
}

#[test]
fn a_backend_that_runs_adds_who_imports_the_file() {
    warm_up();
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let importers: Vec<String> = (0..13).map(|n| format!("src/user{n}.rs")).collect();
    let importers: Vec<&str> = importers.iter().map(String::as_str).collect();
    fake_backend(data.path(), project.path(), &importers, false);
    let card = context(&tool_use(
        project.path(),
        data.path(),
        &edit_of("s1", project.path(), 0),
    ));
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

/// An edit of `file0.rs` of `project` by Claude Code in `session`, run with
/// the variables `env`; the card and the last line of the log in `data`.
fn card_with(project: &Path, data: &Path, session: &str, env: &[(&str, &str)]) -> (String, String) {
    let mut vars: Vec<(&str, &std::ffi::OsStr)> = vec![("CLAUDE_PROJECT_DIR", project.as_os_str())];
    vars.extend(env.iter().map(|(k, v)| (*k, std::ffi::OsStr::new(v))));
    let input = edit_of(session, project, 0).to_string();
    let answer = hook_run(project, data, &input, &["hook", "tool-use"], &vars);
    (context(&answer), log_lines(data).pop().unwrap())
}

/// An address on a network kept for documentation: nothing answers there, and
/// a call to it would wait.
const ANOTHER_MACHINE: &str = "http://192.0.2.1:7411";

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
