//! The tools that open and close projects, and the switches that limit them.

use super::*;

#[test]
fn open_project_adds_the_folder_and_says_what_it_found() {
    let (root, data, closed, open) = scene("open");
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = open.to_string_lossy().into_owned();
    let answer = open_it(&bridge, Some(&path));
    assert!(
        answer.contains("`open` is in CodeLore's project list"),
        "{answer}"
    );
    assert!(
        answer.contains("id: open-1") && answer.contains("path: "),
        "{answer}"
    );
    assert!(answer.contains("wiki: 3 notes in `obsidian/`"), "{answer}");
    assert!(answer.contains("nothing in the folder changed"), "{answer}");
    assert!(answer.contains("`get_overview`") && answer.contains("`sync_wiki`"));
    assert!(backend.seen().contains(&"POST /v1/repos".to_string()));
    // Without an argument it is the folder the agent runs in.
    assert!(open_it(&bridge, None).contains("id: open-1"));
    drop(session);

    let backend = project_backend(&root, &closed, &open, 0);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let answer = open_it(&Bridge::default(), Some(&path));
    assert!(answer.contains("no wiki yet"), "{answer}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn open_project_refuses_a_kept_folder() {
    let (root, data, closed, open) = scene("open-kept");
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    // The path is refused before the call, as for every tool.
    let args = json!({ "repo": closed.to_string_lossy() });
    assert_eq!(
        bridge.screen("open_project", args.as_object()),
        Some(repo_refusal())
    );
    // A kept project named by id is refused by the call itself, and its
    // wiki is not read.
    assert_eq!(open_it(&bridge, Some("closed-1")), repo_refusal());
    assert!(
        backend.seen().iter().all(|r| !r.contains("notes")),
        "{:?}",
        backend.seen()
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn close_project_removes_a_listed_project_by_id_name_or_path() {
    let (root, data, closed, open) = scene("close");
    cl_core::agent_projects::save_close(&data, true).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = open.to_string_lossy().into_owned();
    for repo in ["open-1", "OPEN", path.as_str()] {
        let before = backend.seen().len();
        let answer = close_it(&bridge, Some(repo));
        assert!(
            answer.contains("Removed `open` (id open-1)"),
            "{repo}: {answer}"
        );
        assert!(answer.contains("Nothing on disk was deleted"), "{answer}");
        assert!(
            answer.contains("`open_project` brings the project back"),
            "{answer}"
        );
        let seen = backend.seen();
        assert!(
            seen[before..].contains(&"DELETE /v1/repos/open-1".to_string()),
            "{repo}: {seen:?}"
        );
        assert!(
            !seen[before..].contains(&"POST /v1/repos".to_string()),
            "{seen:?}"
        );
    }
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn close_project_does_not_register_a_path_to_remove_it() {
    let (root, data, closed, open) = scene("close-unlisted");
    let other = root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    cl_core::agent_projects::save_close(&data, true).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let path = other.to_string_lossy().into_owned();
    let answer = close_it(&Bridge::default(), Some(&path));
    assert!(
        answer.contains("is not in CodeLore's project list"),
        "{answer}"
    );
    let seen = backend.seen();
    assert!(
        seen.iter()
            .all(|r| !r.starts_with("POST") && !r.starts_with("DELETE")),
        "{seen:?}"
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn close_project_needs_a_repo() {
    let (root, data, closed, open) = scene("close-bare");
    cl_core::agent_projects::save_close(&data, true).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    for repo in [None, Some(""), Some("  ")] {
        let answer = close_it(&bridge, repo);
        assert!(
            answer.starts_with("Not removed: name the project in `repo`"),
            "{answer}"
        );
        assert!(answer.contains("added again"), "{answer}");
    }
    assert!(backend.seen().is_empty(), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn close_project_refuses_a_kept_folder() {
    let (root, data, closed, open) = scene("close-kept");
    cl_core::agent_projects::save_close(&data, true).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = closed.to_string_lossy().into_owned();
    let args = json!({ "repo": path });
    assert_eq!(
        bridge.screen("close_project", args.as_object()),
        Some(repo_refusal())
    );
    for repo in ["closed-1", "closed", path.as_str()] {
        assert_eq!(close_it(&bridge, Some(repo)), repo_refusal(), "{repo}");
    }
    assert!(
        backend.seen().iter().all(|r| !r.starts_with("DELETE")),
        "{:?}",
        backend.seen()
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn with_opening_off_no_tool_adds_a_folder_to_the_list() {
    let (root, data, closed, open) = scene("open-off");
    // Outside the scene's root, which is itself on the list.
    let other = outside("open-off");
    cl_core::agent_projects::save_open(&data, false).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&other, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = other.to_string_lossy().into_owned();
    // `open_project` and an ordinary tool, by path; and with no argument
    // the folder the agent runs in is such a folder too.
    assert_eq!(open_it(&bridge, Some(&path)), OPEN_OFF);
    assert_eq!(open_it(&bridge, None), OPEN_OFF);
    assert_eq!(said(run(bridge.get_overview(overview_of(&path)))), OPEN_OFF);
    let own = Parameters(RepoParam { repo: None });
    assert_eq!(said(run(bridge.get_overview(own))), OPEN_OFF);
    assert!(OPEN_OFF.contains("\"Agents may open new projects\""));
    let seen = backend.seen();
    assert!(seen.iter().all(|r| !r.starts_with("POST")), "{seen:?}");
    assert!(seen.iter().all(|r| !r.contains("overview")), "{seen:?}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(other);
}

#[test]
fn with_opening_off_a_listed_project_works_by_path_id_and_name() {
    let (root, data, closed, open) = scene("open-off-listed");
    cl_core::agent_projects::save_open(&data, false).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = open.to_string_lossy().into_owned();
    for repo in [path.as_str(), "open-1", "OPEN"] {
        let answer = open_it(&bridge, Some(repo));
        assert!(answer.contains("id: open-1"), "{repo}: {answer}");
        let answer = said(run(bridge.get_overview(overview_of(repo))));
        assert!(answer.starts_with("# Home"), "{repo}: {answer}");
    }
    // The folder the agent runs in is listed.
    assert!(open_it(&bridge, None).contains("id: open-1"));
    let seen = backend.seen();
    assert!(seen.iter().all(|r| !r.starts_with("POST")), "{seen:?}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn closing_is_off_until_the_user_turns_it_on() {
    let (root, data, closed, open) = scene("close-off");
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    // No settings file: opening works, closing is refused.
    assert!(open_it(&bridge, Some("open-1")).contains("id: open-1"));
    for repo in [Some("open-1"), None] {
        assert_eq!(close_it(&bridge, repo), CLOSE_OFF);
    }
    assert!(CLOSE_OFF.contains("\"Agents may close projects\""));
    cl_core::agent_projects::save_close(&data, false).unwrap();
    assert_eq!(close_it(&bridge, Some("open-1")), CLOSE_OFF);
    assert!(backend.seen().iter().all(|r| !r.starts_with("DELETE")));
    // Turned on, with the bridge still running, it works.
    cl_core::agent_projects::save_close(&data, true).unwrap();
    assert!(close_it(&bridge, Some("open-1")).contains("Removed `open`"));
    assert!(
        backend
            .seen()
            .contains(&"DELETE /v1/repos/open-1".to_string())
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn with_opening_off_a_remote_backends_project_is_found_by_name() {
    let (root, data, closed, open) = scene("open-off-remote");
    cl_core::agent_projects::save_open(&data, false).unwrap();
    let listing = json!([{ "id": "remote-1", "name": "proj", "path": "/srv/proj" }]);
    let backend = StandIn::start(move |request, _| match request {
        "GET /v1/repos" => (200, listing.clone()),
        "GET /v1/repos/remote-1/overview" => (200, json!({ "home": "# Remote", "status": {} })),
        _ => (404, json!({ "error": "not here" })),
    });
    let _ = &closed;
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    // A folder of this machine's drive that is not there, with the name.
    let answer = overview_says(&bridge, &root.join("gone").join("proj"));
    assert!(answer.starts_with("# Remote"), "{answer}");
    // Another name is not listed.
    let answer = overview_says(&bridge, &root.join("gone").join("other"));
    assert_eq!(answer, OPEN_OFF);
    assert!(backend.seen().iter().all(|r| !r.starts_with("POST")));
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn with_opening_off_a_folder_of_a_listed_project_answers_for_it() {
    let (root, data, closed, open) = scene("open-off-sub");
    cl_core::agent_projects::save_open(&data, false).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let sub = open.join("crates").join("x");
    std::fs::create_dir_all(&sub).unwrap();
    // Neither is a git repository.
    assert!(overview_says(&bridge, &sub).starts_with("# Home"));
    // Both are the same checkout.
    git(&open, &["init", "-q"]);
    assert!(overview_says(&bridge, &sub).starts_with("# Home"));
    // A repository inside it is another checkout, not listed.
    git(&sub, &["init", "-q"]);
    assert_eq!(overview_says(&bridge, &sub), OPEN_OFF);
    // A folder outside every listed one is no part of any.
    let beside = outside("open-off-sub");
    assert_eq!(overview_says(&bridge, &beside), OPEN_OFF);
    assert!(backend.seen().iter().all(|r| !r.starts_with("POST")));
    drop(session);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(beside);
}

#[test]
fn with_opening_off_a_linked_worktree_of_a_listed_project_says_what_it_is() {
    let (root, data, closed, open) = scene("open-off-worktree");
    cl_core::agent_projects::save_open(&data, false).unwrap();
    git(&open, &["init", "-q", "-b", "main"]);
    git(&open, &["commit", "-q", "--allow-empty", "-m", "first"]);
    let linked = outside("open-off-worktree").join("linked");
    git(
        &open,
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let answer = overview_says(&bridge, &linked);
    assert!(answer.starts_with(OPEN_OFF), "{answer}");
    assert!(
        answer.contains("linked git worktree of the listed project `open`"),
        "{answer}"
    );
    // An ordinary unlisted folder gets no such clause.
    let beside = outside("open-off-plain");
    assert_eq!(overview_says(&bridge, &beside), OPEN_OFF);
    assert!(backend.seen().iter().all(|r| !r.starts_with("POST")));
    drop(session);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(beside);
    let _ = std::fs::remove_dir_all(linked.parent().unwrap());
}

#[test]
fn closing_by_a_name_that_two_projects_have_removes_nothing() {
    let (root, data, _closed, open) = scene("close-twins");
    cl_core::agent_projects::save_close(&data, true).unwrap();
    let listing = json!([
        { "id": "app-1", "name": "App", "path": root.join("a").join("App") },
        { "id": "app-2", "name": "app", "path": root.join("b").join("app") },
    ]);
    let backend = StandIn::start(move |request, _| match request {
        "GET /v1/repos" => (200, listing.clone()),
        "DELETE /v1/repos/app-2" => (200, json!({ "removed": "app-2" })),
        _ => (404, json!({ "error": "not here" })),
    });
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let answer = close_it(&bridge, Some("app"));
    assert!(
        answer.starts_with("Nothing was removed: 2 projects are called `app`"),
        "{answer}"
    );
    assert!(
        answer.contains("id app-1") && answer.contains("id app-2"),
        "{answer}"
    );
    assert!(
        answer.contains(&*root.join("b").join("app").to_string_lossy()),
        "{answer}"
    );
    assert!(backend.seen().iter().all(|r| !r.starts_with("DELETE")));
    // An id is not ambiguous.
    let answer = close_it(&bridge, Some("app-2"));
    assert!(answer.contains("Removed `app` (id app-2)"), "{answer}");
    assert!(
        answer.contains("stays on its screen until the app reloads its list"),
        "{answer}"
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn open_project_does_not_answer_for_a_path_that_is_no_folder() {
    let (root, data, closed, open) = scene("open-gone");
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let gone = root.join("nope").join("open");
    let answer = open_it(&bridge, Some(&gone.to_string_lossy()));
    assert!(answer.contains("is not an existing folder"), "{answer}");
    assert!(backend.seen().is_empty(), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}
