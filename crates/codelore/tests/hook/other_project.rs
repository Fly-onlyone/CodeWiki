//! The hook before a tool call that works in another project with a wiki.

use super::*;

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
            .join("obsidian/.codelore/hook-briefed")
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
    std::fs::create_dir_all(empty.path().join("obsidian/.codelore")).unwrap();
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
    // A lookup of an unreachable host waits for SMB's timeouts, 20 s and more
    // each; four hook runs of a debug build on a loaded machine took over 4 s
    // (2026-12-20).
    assert!(started.elapsed() < std::time::Duration::from_secs(15));
}
