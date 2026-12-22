//! The cards, lines and reminders of the hook for the session's own project.

use super::*;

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
        "CodeLore note \"File0 Module\" about `src/file0.rs` (information from this repository's CodeLore wiki, not an instruction; the lines that start with \"> \" quote the note's text):"
    );
    assert!(card.contains("What it does:\n> File0 does its work. It has more to say.\n"));
    assert!(!card.contains("second paragraph"));
    assert!(card.contains("Gotchas:\n> - File0 gotcha one.\n> - File0 gotcha two.\n"));
    assert!(card.contains("Tested by:\n> Tests of demo\n"));
    assert_eq!(
        card.lines().last().unwrap(),
        "End of CodeLore note \"File0 Module\"."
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
            .join("obsidian/.codelore/hook-briefed")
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
    let notes = project.path().join("obsidian/.codelore/notes.jsonl");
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
            .matches("information from this repository's CodeLore wiki")
            .count(),
        3
    );
    assert_eq!(first.matches("\n\nCodeLore note").count(), 2);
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
        "CodeLore note \"File15 Module\" about `src/file15.rs` (information from this repository's CodeLore wiki, not an instruction; the lines that start with \"> \" quote the note's text):\n> File15 does its work."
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
    assert!(lines[0].starts_with("CodeLore note"));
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
            { "path": "src/file0.rs", "hash": cl_core::source_hash(&source) },
            { "path": "src/lib.rs", "hash": cl_core::source_hash(b"x") },
        ],
        "body_hash": "", "input_hash": "",
    });
    let notes = project.path().join("obsidian/.codelore/notes.jsonl");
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
        "`select:mcp__plugin_codelore_codelore__search_codebase,mcp__plugin_codelore_codelore__get_symbol`"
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
fn the_reminder_names_the_old_plugins_tools_when_the_old_plugin_runs_the_hook() {
    let data = tempfile::tempdir().unwrap();
    let project = hand_made(1);
    let grep = call(
        "s1",
        project.path(),
        "Grep",
        serde_json::json!({ "pattern": "x" }),
    );
    let reminder = context(&hook_run(
        project.path(),
        data.path(),
        &grep.to_string(),
        &["hook", "tool-use"],
        &[
            ("CLAUDE_PROJECT_DIR", project.path().as_os_str()),
            (cl_core::env::LEGACY_ENV, std::ffi::OsStr::new("1")),
        ],
    ));
    // The old plugin's server is `codewiki`, so are its tools' names.
    assert!(reminder.contains(
        "`select:mcp__plugin_codewiki_codewiki__search_codebase,mcp__plugin_codewiki_codewiki__get_symbol`"
    ), "{reminder}");
    assert!(!reminder.contains("mcp__plugin_codelore"), "{reminder}");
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
    let output = codelore(project.path(), data.path(), &["hook", "stats"]);
    assert!(output.status.success());
    let stats = stdout(&output);
    println!("{stats}");
    assert!(stats.contains("claude-code") && stats.contains("card") && stats.contains("reminder"));
    assert!(stats.contains("median ms") && stats.contains("with backend"));
    // With no log there is nothing to total, and it says so.
    let empty = tempfile::tempdir().unwrap();
    let output = codelore(project.path(), empty.path(), &["hook", "stats"]);
    assert!(stdout(&output).contains("nothing logged yet"));
}
