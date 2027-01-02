use super::*;
use cl_core::MANIFEST_DIR;

const START: Option<&str> = Some("startup");
const FIFTY: Count = Count::Notes(50);

#[test]
fn fresh_sessions_get_the_order_of_their_host() {
    for source in ["startup", "resume", "clear"] {
        assert_eq!(
            explain_for(Host::ClaudeCode, true, FIFTY, Some(source), false, false),
            Explain::ClaudeCode(FIFTY)
        );
        assert_eq!(
            explain_for(Host::Codex, true, Count::All, Some(source), false, false),
            Explain::Codex(Count::All)
        );
    }
}

#[test]
fn everything_else_gets_the_facts() {
    for source in [Some("compact"), Some("fork"), Some("other"), None] {
        assert_eq!(
            explain_for(Host::ClaudeCode, true, FIFTY, source, false, false),
            Explain::Facts,
            "{source:?}"
        );
    }
    assert_eq!(
        explain_for(Host::Codex, true, FIFTY, START, true, false),
        Explain::Facts
    );
    assert_eq!(
        explain_for(Host::Codex, true, FIFTY, START, false, true),
        Explain::Facts
    );
    assert_eq!(
        explain_for(Host::ClaudeCode, false, FIFTY, START, false, false),
        Explain::Facts
    );
}

#[test]
fn a_session_of_the_old_plugin_is_told_to_launch_the_old_plugins_agents() {
    for (legacy, plugin, other) in [
        (false, "codelore", "codewiki:"),
        (true, "codewiki", "codelore:"),
    ] {
        let writer = format!("`{plugin}:note-writer`");
        let orders = [
            explain_sentence(Explain::ClaudeCode(Count::Notes(20)), 7, legacy),
            explain_sentence(Explain::ClaudeCode(Count::All), 218, legacy),
            sync_sentence(Explain::ClaudeCode(Count::Notes(5)), legacy).unwrap(),
            stop_reason(None, "abc", Count::Notes(20), legacy),
            stop_reason(None, "abc", Count::Notes(100), legacy),
            stop_reason(None, "abc", Count::All, legacy),
        ];
        for order in &orders {
            assert!(order.contains(&writer), "{order}");
            assert!(!order.contains(other), "{order}");
        }
        let review = review_sentence(Review::ClaudeCode, 2, legacy).unwrap();
        assert!(
            review.contains(&format!("`{plugin}:proposal-reviewer`")),
            "{review}"
        );
        assert!(!review.contains(other), "{review}");
        assert_eq!(plugin_name(legacy), plugin);
    }
}

#[test]
fn a_batch_that_fits_one_agent_launches_one() {
    let text = explain_sentence(Explain::ClaudeCode(Count::Notes(20)), 7, false);
    assert!(
        text.contains("launch the `codelore:note-writer` agent in the background to explain up to 7 waiting notes"),
        "{text}"
    );
    let text = explain_sentence(Explain::ClaudeCode(Count::Notes(20)), 218, false);
    assert!(text.contains("up to 20 waiting notes"), "{text}");
    assert!(text.contains("plan mode") && text.contains("Do not write these notes yourself."));
}

#[test]
fn a_larger_batch_launches_one_agent_for_each_twenty() {
    let text = explain_sentence(Explain::ClaudeCode(FIFTY), 218, false);
    assert!(
        text.contains("launch 3 `codelore:note-writer` agents in the background at once, in one message, and tell 2 of them to explain 20 waiting notes each and the last to explain 10"),
        "{text}"
    );
    let text = explain_sentence(Explain::ClaudeCode(Count::All), 218, false);
    assert!(
        text.contains("launch 11 `codelore:note-writer` agents in the background, never more than 8 at a time: launch the first 8 in one message, and the next one each time one finishes, and tell")
            && text.contains(
                "tell 10 of them to explain 20 waiting notes each and the last to explain 18"
            ),
        "{text}"
    );
    let text = explain_sentence(Explain::ClaudeCode(Count::Notes(100)), 218, false);
    assert!(
        text.contains("launch 5 `codelore:note-writer` agents")
            && text.contains("tell each to explain 20 waiting notes"),
        "{text}"
    );
    let text = explain_sentence(Explain::ClaudeCode(Count::All), 30, false);
    assert!(
        text.contains("launch 2 `codelore:note-writer` agents")
            && text.contains("tell one to explain 20 waiting notes and the other to explain 10"),
        "{text}"
    );
}

#[test]
fn a_wiki_behind_the_code_is_synced_by_one_agent() {
    assert_eq!(sync_sentence(Explain::Facts, false), None);
    let text = sync_sentence(Explain::ClaudeCode(Count::Notes(5)), false).unwrap();
    assert!(
        text.contains("launch the `codelore:note-writer` agent in the background to sync the wiki and explain up to 5 of the notes that wait after it"),
        "{text}"
    );
    assert!(
        text.contains("unless you are in plan mode")
            && text.contains("then go on with their request")
            && text.contains("Do not sync the wiki or write these notes yourself."),
        "{text}"
    );
    // One agent is lent at most one queue's worth, whatever the count.
    for count in [FIFTY, Count::All, Count::Notes(20)] {
        let text = sync_sentence(Explain::ClaudeCode(count), false).unwrap();
        assert!(
            text.contains("explain up to 20 of the notes that wait after it"),
            "{text}"
        );
        assert!(!text.contains("agents"), "{text}");
    }
}

#[test]
fn codex_syncs_a_wiki_behind_the_code_itself() {
    let text = sync_sentence(Explain::Codex(FIFTY), false).unwrap();
    assert!(
        text.contains("call `sync_wiki`, then explain up to 50 of the notes that wait after it")
            && text.contains("`write-notes`")
            && text.contains("listing 20 at a time")
            && text.contains("unless you are in plan mode"),
        "{text}"
    );
    assert!(!text.contains("note-writer"), "{text}");
    let text = sync_sentence(Explain::Codex(Count::All), false).unwrap();
    assert!(
        text.contains("explain every note that waits after it"),
        "{text}"
    );
}

#[test]
fn the_order_at_the_end_of_a_turn_syncs_first_and_launches_by_the_answer() {
    let head = "4b27e8200b1234567890";
    let text = stop_reason(Some("fd47a17d1e0987654321"), head, Count::Notes(20), false);
    assert!(
        text.starts_with(
            "CodeLore: the wiki is behind the code (generated at commit fd47a17d1e, HEAD is 4b27e8200b)."
        ),
        "{text}"
    );
    assert!(
        text.contains("call the MCP tool `sync_wiki` once. If its answer says that notes wait for an explanation, launch the `codelore:note-writer` agent in the background to explain up to 20 waiting notes, stale first. Then tell the user in one line what was done, and stop."),
        "{text}"
    );
    assert!(
        text.contains("Do not write these notes yourself.")
            && text.ends_with("If `sync_wiki` fails, say so in one line and stop."),
        "{text}"
    );
    // A count above one agent's queue, and every note.
    let text = stop_reason(None, head, FIFTY, false);
    assert!(text.contains("generated at commit unknown"), "{text}");
    assert!(
        text.contains("launch one `codelore:note-writer` agent in the background for each 20 of them, for at most 50 notes in all, at once, in one message"),
        "{text}"
    );
    let text = stop_reason(None, head, Count::All, false);
    assert!(
        text.contains(
            "for each 20 of them, never more than 8 at a time: launch the first 8 in one message, and the next one each time one finishes, and tell each how many to explain"
        ),
        "{text}"
    );
    assert!(!text.contains("at most"), "{text}");
    assert!(!text.contains("at once"), "{text}");
    assert_eq!(text.lines().count(), 1);
}

#[test]
fn codex_explains_the_count_itself_in_batches() {
    let text = explain_sentence(Explain::Codex(FIFTY), 218, false);
    assert!(
        text.contains("explain up to 50 waiting notes") && text.contains("listing 20 at a time"),
        "{text}"
    );
    let text = explain_sentence(Explain::Codex(Count::All), 218, false);
    assert!(text.contains("explain every waiting note"), "{text}");
    assert!(!text.contains("note-writer"), "{text}");
}

/// A folder that holds a vault, as `vault_root` knows it.
fn project(root: &Path) {
    std::fs::create_dir_all(root.join(VAULT_DIR).join(MANIFEST_DIR)).unwrap();
}

#[test]
fn a_vault_made_by_codewiki_is_found_too() {
    let dir = tempfile::tempdir().unwrap();
    let inner = dir.path().join("src");
    std::fs::create_dir_all(&inner).unwrap();
    assert_eq!(vault_root(&inner), None);
    std::fs::create_dir_all(dir.path().join(VAULT_DIR).join(".codewiki")).unwrap();
    assert_eq!(vault_root(&inner), Some(dir.path().to_path_buf()));
}

#[test]
fn a_tool_call_works_where_the_file_it_names_is() {
    let dir = tempfile::tempdir().unwrap();
    let (src, other) = (dir.path().join("src"), dir.path().join("other"));
    std::fs::create_dir_all(&src).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(src.join("lib.rs"), "").unwrap();
    let (src, other) = (src.canonicalize().unwrap(), other.canonicalize().unwrap());
    let cwd = other.to_string_lossy().into_owned();
    let at = |tool: serde_json::Value| {
        tool_place(&serde_json::json!({ "cwd": cwd, "tool_input": tool }))
    };
    let file = src.join("lib.rs").to_string_lossy().into_owned();
    // A file, its folder, or a file not made yet: the folder it is in.
    assert_eq!(
        at(serde_json::json!({ "file_path": file })),
        Some(src.clone())
    );
    assert_eq!(
        at(serde_json::json!({ "notebook_path": src.join("n.ipynb") })),
        Some(src.clone())
    );
    assert_eq!(
        at(serde_json::json!({ "path": src.join("a").join("b.rs") })),
        Some(src.clone())
    );
    assert_eq!(at(serde_json::json!({ "path": &src })), Some(src.clone()));
    // The file wins over the path, a relative one is read against `cwd`.
    assert_eq!(
        at(serde_json::json!({ "file_path": file, "path": &other })),
        Some(src.clone())
    );
    let up = serde_json::json!({ "cwd": &src, "tool_input": { "file_path": "../other/x.rs" } });
    assert_eq!(tool_place(&up), Some(other.clone()));
    // A shell tool, or a search without a path, works where it runs.
    assert_eq!(
        at(serde_json::json!({ "command": "ls ../src" })),
        Some(other.clone())
    );
    assert_eq!(at(serde_json::json!({ "path": "" })), Some(other.clone()));
}

#[test]
fn an_input_without_a_place_gives_none() {
    for input in [
        serde_json::json!({}),
        serde_json::json!("text"),
        serde_json::json!({ "tool_input": { "command": "ls" } }),
        // A relative path with no `cwd` to read it against.
        serde_json::json!({ "tool_input": { "file_path": "a.rs" } }),
        serde_json::json!({ "cwd": "", "tool_input": {} }),
    ] {
        assert_eq!(tool_place(&input), None, "{input}");
    }
}

#[test]
fn only_a_place_in_another_project_with_a_wiki_counts() {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let (own, other, bare) = (base.join("own"), base.join("other"), base.join("bare"));
    for folder in [&own, &other, &bare, &other.join("deep"), &own.join("sub")] {
        std::fs::create_dir_all(folder).unwrap();
    }
    project(&own);
    project(&other);
    // Another project, from any folder in it.
    assert_eq!(
        other_project(&other.join("deep"), &own),
        Some(other.clone())
    );
    assert_eq!(other_project(&other, &own), Some(other.clone()));
    // Its own project, and a folder in it, never.
    assert_eq!(other_project(&own, &own), None);
    assert_eq!(other_project(&own.join("sub"), &own), None);
    // A project with a wiki of its own inside the session's project is
    // part of it.
    project(&own.join("sub"));
    assert_eq!(other_project(&own.join("sub"), &own), None);
    // No wiki, no briefing.
    assert_eq!(other_project(&bare, &own), None);
    // The session may be in a project with no wiki.
    assert_eq!(other_project(&other, &bare), Some(other.clone()));
}

#[test]
fn the_text_for_another_project_states_facts_and_names_the_repo() {
    let facts = "CodeLore: this repository has a maintained wiki of 12 notes in `obsidian/`. Its home note is `obsidian/_HOME.md`.\nThe wiki is up to date with the code at HEAD.\n";
    let text = other_project_text(
        Path::new(r"\\?\D:\work\session"),
        Path::new(r"\\?\D:\work\other"),
        facts,
    );
    let mut lines = text.lines();
    assert_eq!(
        lines.next().unwrap(),
        r"CodeLore: this call works in `D:\work\other`, which is another project than this session's (`D:\work\session`). The lines below describe `D:\work\other`, not the session's project."
    );
    assert!(text.contains(facts), "{text}");
    let last = text.lines().last().unwrap();
    assert!(
        last.starts_with(
            r"The CodeLore MCP tools answer for it when called with `repo` set to `D:\work\other`"
        ) && last.contains("`get_overview`")
            && last.contains("`get_context`"),
        "{last}"
    );
    // Nothing orders: this project is not the session's.
    for order in [
        "note-writer",
        "launch",
        "auto explaining",
        "Call them",
        "You must",
    ] {
        assert!(!text.contains(order), "{order}: {text}");
    }
    // The host cuts at 10,000 characters.
    let long = other_project_text(Path::new("a"), Path::new("b"), &"x".repeat(20_000));
    assert!(long.chars().count() <= TOOL_USE_LIMIT);
}

#[test]
fn a_path_on_another_machine_is_no_place() {
    for path in [
        r"\\host\share\a.rs",
        "//host/share/a.rs",
        r"\\?\UNC\host\share",
        r"\\.\pipe\x",
    ] {
        assert!(is_remote(path), "{path}");
        let input = serde_json::json!({ "cwd": path, "tool_input": {} });
        assert_eq!(tool_place(&input), None, "{path}");
    }
    for path in [r"\\?\D:\work", r"D:\work", "/tmp/x", "a/b", r"\x"] {
        assert!(!is_remote(path), "{path}");
    }
}

/// 1,824 waiting notes with "Unlimited" ordered 92 agents at once (issue 36).
#[test]
fn no_order_launches_more_writers_at_once_than_the_backend_serves() {
    let at_the_cap = MAX_WRITERS * crate::explanations::MAX_LIMIT;
    let text = launch_order(at_the_cap, false);
    assert!(text.contains("launch 8 `"), "{text}");
    assert!(text.contains("at once, in one message"), "{text}");
    let text = launch_order(at_the_cap + 1, false);
    assert!(text.contains("launch 9 `"), "{text}");
    assert!(text.contains("never more than 8 at a time"), "{text}");
    assert!(!text.contains("at once"), "{text}");
    let text = launch_order(1824, false);
    assert!(text.contains("launch 92 `"), "{text}");
    assert!(text.contains("never more than 8 at a time"), "{text}");
}

#[test]
fn a_repository_without_a_list_of_features_orders_one() {
    let text = features_line(Explain::ClaudeCode(FIFTY), None).unwrap();
    assert!(
        text.starts_with("Features: this repository has no list of what the software does, by feature. The user turned on auto explaining: when the user sends their first message, unless you are in plan mode, launch the `codelore:feature-writer` agent in the background to write the list of features,"),
        "{text}"
    );
    assert!(
        text.ends_with("then go on with their request. Do not write the list yourself.\n"),
        "{text}"
    );
    let text = features_line(Explain::Codex(Count::All), None).unwrap();
    assert!(
        text.contains("after you finish the user's first request, unless you are in plan mode, write the list of features with the `write-features` skill"),
        "{text}"
    );
    assert!(!text.contains("feature-writer"), "{text}");
    // Without an order it is a fact, with how to get one.
    let text = features_line(Explain::Facts, None).unwrap();
    assert!(
        text.contains("no list") && text.contains("`write-features`"),
        "{text}"
    );
    assert!(
        !text.contains("auto explaining") && !text.contains("launch"),
        "{text}"
    );
    assert_eq!(text.lines().count(), 1);
}

#[test]
fn a_list_that_leaves_out_more_than_a_tenth_orders_an_update() {
    let orders = [Explain::ClaudeCode(FIFTY), Explain::Codex(FIFTY)];
    for explain in orders {
        for placed in [(0, 0), (0, 50), (5, 50)] {
            assert_eq!(features_line(explain, Some(placed)), None, "{placed:?}");
        }
        let text = features_line(explain, Some((6, 50))).unwrap();
        assert!(
            text.starts_with(
                "Features: 6 of 50 notes about the code are in no feature of the list."
            ) && text.contains("update the list of features"),
            "{text}"
        );
        assert!(!text.contains("write the list"), "{text}");
    }
    assert_eq!(features_line(Explain::Facts, Some((50, 50))), None);
}
