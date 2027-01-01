//! A session in a folder kept from coding agents: every tool is refused, save
//! `open_project` for another folder.

use super::*;

/// What a call of `tool` with these arguments says to the agent, the check
/// before the call included.
fn call(bridge: &Bridge, tool: &str, repo: Option<&str>) -> String {
    let arguments = json!({ "repo": repo });
    match bridge.screen(tool, arguments.as_object()) {
        Some(refusal) => refusal,
        None => open_it(bridge, repo),
    }
}

fn writes(backend: &StandIn) -> Vec<String> {
    let mut seen = backend.seen();
    seen.retain(|request| !request.starts_with("GET"));
    seen
}

#[test]
fn a_kept_session_opens_another_folder_and_hears_that_the_rest_stays_off() {
    let (root, data, closed, open) = scene("kept-opens");
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&closed, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let answer = call(&bridge, "open_project", Some(&open.to_string_lossy()));
    assert!(
        answer.starts_with("`open` is in CodeLore's project list.\nid: open-1\npath: "),
        "{answer}"
    );
    assert!(answer.contains("wiki: 3 notes"), "{answer}");
    assert!(
        answer.contains("CodeLore's other tools stay off here"),
        "{answer}"
    );
    for next in ["Next:", "get_overview", "sync_wiki"] {
        assert!(!answer.contains(next), "{next}: {answer}");
    }
    let kept = closed.to_string_lossy();
    assert!(!answer.contains(&*kept), "{answer}");
    assert_eq!(writes(&backend), ["POST /v1/repos"]);
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn every_other_tool_is_still_refused_in_a_kept_session() {
    let (root, data, closed, open) = scene("kept-others");
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&closed, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let refusal = cl_core::agents_off::refusal(&closed);
    let tools: Vec<String> = Bridge::tool_router()
        .list_all()
        .into_iter()
        .map(|tool| tool.name.into_owned())
        .filter(|name| name != "open_project")
        .collect();
    assert_eq!(tools.len(), 30, "{tools:?}");
    for named in [
        json!({}),
        json!({ "repo": open }),
        json!({ "repo": "open-1" }),
    ] {
        for tool in &tools {
            assert_eq!(
                bridge.screen(tool, named.as_object()),
                Some(refusal.clone()),
                "{tool} {named}"
            );
        }
    }
    assert!(backend.seen().is_empty(), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_kept_session_opens_no_kept_folder_and_not_its_own() {
    let (root, data, closed, open) = scene("kept-own");
    let inside = closed.join("crates");
    std::fs::create_dir_all(&inside).unwrap();
    let second = root.join("second");
    std::fs::create_dir_all(&second).unwrap();
    cl_core::agents_off::add(&data, &second).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&closed, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = |folder: &Path| folder.to_string_lossy().into_owned();
    let (closed, inside, second, root_path) =
        (path(&closed), path(&inside), path(&second), path(&root));
    for repo in [
        // None, and what is none: the folder the agent runs in.
        None,
        Some(""),
        Some("  "),
        Some("."),
        Some("crates"),
        Some("no-such-project"),
        Some(closed.as_str()),
        Some(inside.as_str()),
        // Another kept one, and one that holds the kept ones.
        Some(second.as_str()),
        Some(r"..\second"),
        Some(root_path.as_str()),
        Some(".."),
        // The same by what the project list calls them.
        Some("closed-1"),
        Some("CLOSED"),
        Some("holder"),
    ] {
        assert_eq!(
            call(&bridge, "open_project", repo),
            repo_refusal(),
            "{repo:?}"
        );
        // The work itself refuses as well, should the check let one through.
        if repo.is_none_or(|repo| !repo.trim().is_empty()) {
            assert_eq!(open_it(&bridge, repo), repo_refusal(), "{repo:?}");
        }
    }
    assert!(writes(&backend).is_empty(), "{:?}", backend.seen());
    assert!(!repo_refusal().contains(&closed));
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_kept_session_opens_a_listed_project_by_id_and_name() {
    let (root, data, closed, open) = scene("kept-listed");
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&closed, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    for repo in ["open-1", "OPEN"] {
        let answer = call(&bridge, "open_project", Some(repo));
        assert!(answer.contains("id: open-1"), "{repo}: {answer}");
        assert!(answer.contains("other tools stay off here"), "{answer}");
    }
    assert!(writes(&backend).is_empty(), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_session_kept_by_its_project_folder_alone_has_the_same_exception() {
    let (root, data, closed, open) = scene("kept-project");
    let other = outside("kept-project");
    let backend = project_backend(&root, &closed, &open, 3);
    let project = closed.to_string_lossy().into_owned();
    let session = Session::start_with(&other, &data, Some(&project), Some(&backend.url));
    let bridge = Bridge::default();
    let answer = call(&bridge, "open_project", Some(&open.to_string_lossy()));
    assert!(answer.contains("other tools stay off here"), "{answer}");
    // Its working folder is not kept, but the session is.
    assert_eq!(
        bridge.screen("open_project", json!({}).as_object()),
        Some(repo_refusal())
    );
    assert_eq!(
        bridge.screen("get_overview", json!({ "repo": open }).as_object()),
        Some(cl_core::agents_off::refusal(&closed))
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(other);
}

#[test]
fn with_opening_off_a_kept_session_adds_no_folder() {
    let (root, data, closed, open) = scene("kept-open-off");
    let other = outside("kept-open-off");
    cl_core::agent_projects::save_open(&data, false).unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&closed, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let answer = call(&bridge, "open_project", Some(&other.to_string_lossy()));
    assert_eq!(answer, OPEN_OFF);
    // One that is listed is found, as in any session.
    let answer = call(&bridge, "open_project", Some(&open.to_string_lossy()));
    assert!(answer.contains("id: open-1"), "{answer}");
    assert!(writes(&backend).is_empty(), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
    let _ = std::fs::remove_dir_all(other);
}

#[test]
fn a_list_that_cannot_be_read_refuses_open_project_too() {
    let (root, data, closed, open) = scene("kept-broken");
    let file = cl_core::agents_off::file(&data);
    std::fs::write(&file, "{").unwrap();
    let backend = project_backend(&root, &closed, &open, 3);
    let session = Session::start_with(&closed, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = open.to_string_lossy().into_owned();
    let unreadable = cl_core::agents_off::unreadable(&file);
    assert_eq!(call(&bridge, "open_project", Some(&path)), unreadable);
    assert_eq!(open_it(&bridge, Some(&path)), unreadable);
    assert!(backend.seen().is_empty(), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn every_text_an_agent_reads_names_the_same_exception() {
    let exception = cl_core::agents_off::EXCEPTION;
    let refusal = cl_core::agents_off::refusal(Path::new("x"));
    assert!(refusal.ends_with(exception), "{refusal}");
    let instructions = crate::server::instructions(false);
    assert!(instructions.contains(exception), "{instructions}");
    let tools = Bridge::tool_router().list_all();
    let open = tools.iter().find(|t| t.name == "open_project").unwrap();
    let description = open.description.as_deref().unwrap_or_default();
    assert!(description.contains(exception), "{description}");
}
