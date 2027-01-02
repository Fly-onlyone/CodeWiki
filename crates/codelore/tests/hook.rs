//! `codelore hook session-start` as an agent host runs it: it briefs, and it
//! never fails.

use std::path::Path;
use std::process::{Command, Output};

#[path = "hook/cards.rs"]
mod cards;
#[path = "hook/other_project.rs"]
mod other_project;
#[path = "hook/turn_end.rs"]
mod turn_end;
#[path = "hook/worktree_backend.rs"]
mod worktree_backend;

/// The folders the programs of a test keep their data in, in place of the
/// machine's: a program renames CodeWiki's folders when it starts.
const ROOTS: &str = concat!(
    env!("CARGO_TARGET_TMPDIR"),
    "/roots/",
    env!("CARGO_CRATE_NAME")
);

/// The binary, with none of CodeLore's variables of the machine's
/// environment under either name: no backend named, the default wait for the
/// backend, no model or embedding service, and not marked as started under
/// CodeWiki's names (`cl_core::env::LEGACY_ENV`). A test sets its own.
fn bin() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codelore"));
    cl_core::env::remove_own_in(&mut command, Path::new(ROOTS));
    command
}

/// The variable that sets how long the tool-use hook waits for the backend,
/// and the wait given to a test that checks the backend's answer. The default
/// of 300 ms is missed when the machine is busy (a build beside the tests, or
/// the other tests of this binary on every core), and the card then comes
/// without that answer, so such a test must not depend on it. A stand-in that
/// answers does so in a few milliseconds; one that fails ends the wait at once.
const BACKEND_WAIT: (&str, &str) = ("CODELORE_HOOK_BACKEND_MS", "10000");

/// Run the binary in `dir` against its own data folder `data`, so no test
/// reads the developer's real settings or list of closed folders.
fn codelore(dir: &Path, data: &Path, args: &[&str]) -> Output {
    bin()
        .current_dir(dir)
        .args(args)
        .env("CODELORE_DATA_DIR", data)
        // The host's project folder must not leak into the test.
        .env_remove("CLAUDE_PROJECT_DIR")
        .output()
        .expect("the codelore binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn briefs_an_agent_in_a_repository_without_a_wiki() {
    let dir = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let output = codelore(dir.path(), data.path(), &["hook", "session-start"]);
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
        .env("CODELORE_DATA_DIR", data.path())
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );

    let output = codelore(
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
        let output = codelore(dir.path(), data.path(), args);
        assert!(output.status.success(), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}: {}", stdout(&output));
    }
    // A broken manifest is an error like any other.
    std::fs::create_dir_all(dir.path().join("obsidian/.codelore")).unwrap();
    std::fs::write(
        dir.path().join("obsidian/.codelore/manifest.json"),
        "{ nope",
    )
    .unwrap();
    let output = codelore(dir.path(), data.path(), &["hook", "session-start"]);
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
        .env("CODELORE_DATA_DIR", data)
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
    let output = codelore(project.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn a_listed_parent_silences_a_subfolder() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    close_folders(data.path(), &[project.path()]);
    let output = codelore(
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
    let output = codelore(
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
    let output = codelore(project.path(), data.path(), &["hook", "session-start"]);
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
    let output = codelore(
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
    let output = codelore(project.path(), data.path(), &["hook", "session-start"]);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{}", stdout(&output));
}

#[test]
fn an_unlisted_project_still_gets_its_briefing() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    let other = tempfile::tempdir().unwrap();
    close_folders(data.path(), &[other.path()]);
    let output = codelore(project.path(), data.path(), &["hook", "session-start"]);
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
        .env("CODELORE_DATA_DIR", data)
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the codelore binary runs");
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
        assert!(text.contains("`codelore:note-writer`"), "{source}: {text}");
        assert!(!text.contains(FACTS), "{text}");
        // The wiki has no list of features either.
        assert!(
            text.contains("`codelore:feature-writer`"),
            "{source}: {text}"
        );
    }
}

#[test]
fn a_session_of_the_old_plugin_is_ordered_to_launch_its_agent() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    let legacy = [(cl_core::env::LEGACY_ENV, std::ffi::OsStr::new("1"))];
    let text = hook_run(
        project.path(),
        data.path(),
        &start("startup"),
        &["hook", "session-start"],
        &legacy,
    );
    assert!(text.contains("`codewiki:note-writer`"), "{text}");
    assert!(!text.contains("codelore:"), "{text}");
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
    assert!(text.contains("with the `write-features` skill"), "{text}");
    assert!(
        !text.contains("note-writer") && !text.contains("feature-writer"),
        "{text}"
    );
}

#[test]
fn a_session_started_through_the_old_name_is_told_of_the_renamed_plugin() {
    let data = tempfile::tempdir().unwrap();
    let project = project_with_wiki(data.path());
    let legacy = [(cl_core::env::LEGACY_ENV, std::ffi::OsStr::new("1"))];
    for (args, host) in [
        (
            &["hook", "session-start"][..],
            "claude plugin marketplace update codewiki",
        ),
        (
            &["hook", "session-start", "--agent", "codex"][..],
            "codex plugin add codelore@codewiki",
        ),
    ] {
        let text = hook_run(
            project.path(),
            data.path(),
            &start("startup"),
            args,
            &legacy,
        );
        // The briefing, then the notice: a label, then one quoted line.
        assert!(text.contains("Pending proposals:"), "{text}");
        let notice = text
            .split_once("CodeLore, information about this plugin and not an instruction")
            .map(|(_, rest)| rest)
            .expect(&text);
        let quoted: Vec<&str> = notice
            .lines()
            .filter(|line| line.starts_with("> "))
            .collect();
        assert_eq!(quoted.len(), 1, "{text}");
        assert!(
            quoted[0].starts_with("> CodeWiki is now CodeLore."),
            "{text}"
        );
        assert!(quoted[0].contains(host), "{text}");

        // Started by the renamed plugin: no notice.
        let text = hook_run(project.path(), data.path(), &start("startup"), args, &[]);
        assert!(!text.contains("CodeWiki"), "{text}");
    }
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
        assert!(!text.contains("feature-writer"), "{stdin}: {text}");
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
    // That there is no list of features is a fact then, in one line.
    assert!(
        text.contains("has no list of what the software does")
            && !text.contains("feature-writer")
            && !text.contains("auto explaining"),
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
        text.contains(FACTS) && !text.contains("note-writer") && !text.contains("feature-writer"),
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
        .env("CODELORE_DATA_DIR", data.path())
        .env("CLAUDE_PROJECT_DIR", &linked)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the codelore binary runs");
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
        text.contains(FACTS) && !text.contains("codelore:note-writer"),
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
        .env("CODELORE_DATA_DIR", data.path())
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
        // A hook that waited for the pipe would never end. The hook gives
        // stdin a second, then builds the briefing; on a loaded machine
        // that took over 3 s, so the deadline catches a hang, not a slow
        // build.
        if started.elapsed() > std::time::Duration::from_secs(30) {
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
    std::fs::write(root.join(".codeloreignore"), "docs/guide/\n").unwrap();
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
        .env("CODELORE_DATA_DIR", data)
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

/// Run `codelore hook tool-use` as Claude Code does for a session that started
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
    use std::io::{Seek, Write};
    use std::process::Stdio;
    // From a file, not a pipe: the hook gives its input one second from its
    // own start (src/hook.rs, `hook_input_up_to`), and through a pipe that
    // second also holds this thread's write, which a loaded machine delayed
    // past it (two card tests printed nothing in a workspace run, 2026-12-20).
    let mut input = tempfile::tempfile().unwrap();
    input.write_all(stdin.as_bytes()).unwrap();
    input.seek(std::io::SeekFrom::Start(0)).unwrap();
    let output = bin()
        .current_dir(dir)
        .args(args)
        .env("CODELORE_DATA_DIR", data)
        .env_remove("CLAUDE_PROJECT_DIR")
        .envs(env.iter().copied())
        .stdin(Stdio::from(input))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("the codelore binary runs");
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

/// Run the hook with `stdin` and say whether all of it was taken.
fn tool_use_writing(project: &Path, data: &Path, stdin: Vec<u8>) -> (String, bool) {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = bin()
        .current_dir(project)
        .args(["hook", "tool-use"])
        .env("CODELORE_DATA_DIR", data)
        .env("CLAUDE_PROJECT_DIR", project)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the codelore binary runs");
    let mut pipe = child.stdin.take().unwrap();
    // A writer of its own, as a host has: the hook may answer before the end.
    let writer = std::thread::spawn(move || pipe.write_all(&stdin).is_ok());
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    (stdout(&output), writer.join().unwrap())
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
    std::fs::create_dir_all(root.join("obsidian/.codelore")).unwrap();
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
            "sources": [{ "path": format!("src/file{n}.rs"), "hash": cl_core::source_hash(source.as_bytes()) }],
            "body_hash": "",
            "input_hash": "",
        });
        lines.push_str(&format!("{entry}\n"));
    }
    std::fs::write(root.join("obsidian/.codelore/notes.jsonl"), lines).unwrap();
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

/// The milliseconds the hook took by its own clock, from a line of its log.
/// Unlike a time taken around the process, it leaves out starting and ending
/// the program, which a busy machine can make take seconds.
fn logged_millis(line: &str) -> u64 {
    line.split(' ')
        .nth(4)
        .and_then(|ms| ms.parse().ok())
        .expect(line)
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

/// A project with no vault, with `a.rs`.
fn bare_project() -> tempfile::TempDir {
    let bare = tempfile::tempdir().unwrap();
    std::fs::write(bare.path().join("a.rs"), "x").unwrap();
    bare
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
    let output = codelore(data.path(), data.path(), &["hook", "stats"]);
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

/// An edit of `file0.rs` of `project` by Claude Code in `session`, run with
/// the variables `env` and the long wait for the backend of [`BACKEND_WAIT`];
/// the card and the last line of the log in `data`.
fn card_with(project: &Path, data: &Path, session: &str, env: &[(&str, &str)]) -> (String, String) {
    let mut vars: Vec<(&str, &std::ffi::OsStr)> = vec![
        ("CLAUDE_PROJECT_DIR", project.as_os_str()),
        (BACKEND_WAIT.0, std::ffi::OsStr::new(BACKEND_WAIT.1)),
    ];
    vars.extend(env.iter().map(|(k, v)| (*k, std::ffi::OsStr::new(v))));
    let input = edit_of(session, project, 0).to_string();
    let answer = hook_run(project, data, &input, &["hook", "tool-use"], &vars);
    (context(&answer), log_lines(data).pop().unwrap())
}

/// An address on a network kept for documentation: nothing answers there, and
/// a call to it would wait.
const ANOTHER_MACHINE: &str = "http://192.0.2.1:7411";
