//! Calls and tools that a folder kept from coding agents refuses.

use super::*;

#[test]
fn an_id_or_name_naming_a_kept_repo_is_refused_after_one_lookup() {
    let (root, data, closed, open) = scene("by-id");
    let listing = repos(&root, &closed, &open);
    let backend = StandIn::start(move |request, _| match request {
        "GET /v1/repos" => (200, listing.clone()),
        _ => (404, json!({ "error": "not here" })),
    });
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    // By id, by name in any case, and a repository that holds the entry.
    for repo in ["closed-1", "CLOSED", "holder-1", "holder"] {
        let args = json!({ "repo": repo });
        assert_eq!(
            bridge.screen("get_overview", args.as_object()),
            Some(repo_refusal()),
            "{repo}"
        );
    }
    // One lookup each, and nothing else: no registration, no tool.
    assert_eq!(backend.seen(), vec!["GET /v1/repos"; 4]);
    let fine = json!({ "repo": "open-1" });
    assert_eq!(bridge.screen("get_overview", fine.as_object()), None);
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn call_refuses_a_kept_repo_that_screen_could_not_look_up() {
    let (root, data, closed, open) = scene("late");
    let listing = repos(&root, &closed, &open);
    // The backend is still starting when `screen` asks, then answers.
    let backend = StandIn::start(move |request, count| match request {
        "GET /v1/repos" if count == 0 => (500, json!({ "error": "starting" })),
        "GET /v1/repos" => (200, listing.clone()),
        _ => (200, json!({ "home": "# Home", "status": {} })),
    });
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let args = json!({ "repo": "closed-1" });
    assert_eq!(bridge.screen("get_overview", args.as_object()), None);
    let answer = said(run(bridge.get_overview(overview_of("closed-1"))));
    assert_eq!(answer, repo_refusal());
    assert!(
        backend.seen().iter().all(|r| !r.contains("overview")),
        "{:?}",
        backend.seen()
    );
    // An open repository is not held up by the check.
    let answer = said(run(bridge.get_overview(overview_of("open-1"))));
    assert!(answer.starts_with("# Home"), "{answer}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_refusal_from_the_work_reaches_the_agent_as_a_normal_result() {
    let Ok(CallToolResponse::Complete(result)) = answered(Err(refused(repo_refusal()))) else {
        panic!("a refusal is not a result");
    };
    assert_ne!(result.is_error, Some(true));
    assert_eq!(said(Ok(result)), repo_refusal());
    // Any other error stays an error.
    let other = answered(Err(failed("backend request failed".to_string())));
    assert!(matches!(other, Err(e) if e.message == "backend request failed"));
}

#[test]
fn call_refuses_a_kept_repo_reached_by_the_name_fallback() {
    let (root, data, closed, open) = scene("fallback");
    // An existing folder, not kept, with the kept repository's name.
    let namesake = root.join("other").join("closed");
    std::fs::create_dir_all(&namesake).unwrap();
    let listing = repos(&root, &closed, &open);
    let backend = StandIn::start(move |request, _| match request {
        "POST /v1/repos" => (500, json!({ "error": "cannot save repos.json" })),
        "GET /v1/repos" => (200, listing.clone()),
        _ => (200, json!({ "home": "# Home", "status": {} })),
    });
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let path = namesake.to_string_lossy().into_owned();
    let args = json!({ "repo": path });
    assert_eq!(bridge.screen("get_overview", args.as_object()), None);
    let answer = said(run(bridge.get_overview(overview_of(&path))));
    assert_eq!(answer, repo_refusal());
    assert!(
        backend.seen().iter().all(|r| !r.contains("overview")),
        "{:?}",
        backend.seen()
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn call_checks_a_repository_registered_by_the_call() {
    let (root, data, closed, open) = scene("fresh");
    let listing = repos(&root, &closed, &open);
    let fresh = open.clone();
    let backend = StandIn::start(move |request, _| match request {
        "GET /v1/repos" => (200, listing.clone()),
        "POST /v1/repos" => (
            200,
            json!({ "id": "fresh-1", "name": "open", "path": fresh }),
        ),
        "GET /v1/repos/fresh-1" => (200, json!({ "id": "fresh-1", "path": fresh })),
        _ => (200, json!({ "home": "# Home", "status": {} })),
    });
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let answer = said(run(
        bridge.get_overview(Parameters(RepoParam { repo: None }))
    ));
    assert!(answer.starts_with("# Home"), "{answer}");
    assert_eq!(
        backend.seen(),
        [
            "GET /v1/repos",
            "POST /v1/repos",
            "GET /v1/repos/fresh-1",
            "GET /v1/repos/fresh-1/overview"
        ]
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn cross_project_tools_leave_out_kept_and_holding_repos() {
    let (root, data, closed, open) = scene("hide");
    let listing = repos(&root, &closed, &open);
    let backend = StandIn::start(move |request, _| match request {
        "GET /v1/repos" => (200, listing.clone()),
        "GET /v1/workspace" => (
            200,
            json!({
                "repos": [
                    { "name": "closed", "id": "closed-1", "path": "c", "files": 1 },
                    { "name": "holder", "id": "holder-1", "path": "h", "files": 2 },
                    { "name": "open", "id": "open-1", "path": "o", "files": 3 },
                ],
                "shared_dependencies": [
                    { "name": "serde", "repos": ["closed", "holder", "open"] },
                ],
            }),
        ),
        "GET /v1/workspace/contracts" => (
            200,
            json!({
                "repos": [
                    { "repo": "closed", "provided": 1, "consumed": 0 },
                    { "repo": "holder", "provided": 2, "consumed": 0 },
                    { "repo": "open", "provided": 3, "consumed": 0 },
                ],
                "errors": [], "matched": [], "unprovided": [], "unconsumed": [],
            }),
        ),
        _ => (404, json!({ "error": "not here" })),
    });
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();

    let listed: Value = serde_json::from_str(&said(run(bridge.list_repos()))).unwrap();
    let names: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["name"].as_str())
        .collect();
    assert_eq!(names, ["open"]);

    let workspace = said(run(bridge.get_workspace()));
    assert!(workspace.starts_with("open (open-1)\n"), "{workspace}");
    assert!(
        !workspace.contains("closed") && !workspace.contains("holder"),
        "{workspace}"
    );
    assert!(!workspace.contains("serde"), "{workspace}");

    let contracts = said(run(bridge.get_contracts(Parameters(ContractsParams {
        workspace: Some(true),
        repo: None,
    }))));
    assert!(contracts.starts_with("open: 3 provided"), "{contracts}");
    assert!(
        !contracts.contains("closed") && !contracts.contains("holder"),
        "{contracts}"
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn cross_project_tools_refuse_when_the_list_is_broken() {
    let (root, data, _, open) = scene("hide-broken");
    let file = cl_core::agents_off::file(&data);
    std::fs::write(&file, "{").unwrap();
    let backend = StandIn::start(|_, _| (200, json!([])));
    let session = Session::start_with(&open, &data, None, Some(&backend.url));
    let bridge = Bridge::default();
    let unreadable = cl_core::agents_off::unreadable(&file);
    assert_eq!(said(run(bridge.list_repos())), unreadable);
    assert_eq!(said(run(bridge.get_workspace())), unreadable);
    assert!(backend.seen().is_empty(), "{:?}", backend.seen());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_session_in_a_folder_that_holds_a_kept_one_is_refused() {
    let (root, data, closed, _) = scene("holder");
    let session = Session::start(&root, &data, None);
    let bridge = Bridge::default();
    assert_eq!(
        bridge.screen("get_overview", None),
        Some(cl_core::agents_off::refusal(&closed))
    );
    assert!(bridge.backend.lock().unwrap().is_none());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn screen_refuses_before_any_backend_starts() {
    let (root, data, closed, _) = scene("folder");
    let session = Session::start(&closed, &data, None);
    let bridge = Bridge::default();
    assert_eq!(
        bridge.screen("get_overview", None),
        Some(cl_core::agents_off::refusal(&closed))
    );
    assert!(bridge.backend.lock().unwrap().is_none());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn screen_refuses_a_covered_repo_path_without_a_backend() {
    let (root, data, closed, open) = scene("repo");
    let session = Session::start(&open, &data, None);
    let bridge = Bridge::default();
    // Below the entry, and a folder that holds it: refused for that
    // repository alone, with no path named.
    for repo in [closed.join("sub"), root.clone()] {
        let args = json!({ "repo": repo.to_string_lossy() });
        assert_eq!(
            bridge.screen("get_overview", args.as_object()),
            Some(repo_refusal()),
            "{}",
            repo.display()
        );
    }
    // The open folder, and a path outside the list, are fine.
    assert_eq!(bridge.screen("get_overview", None), None);
    let other = json!({ "repo": open.to_string_lossy() });
    assert_eq!(bridge.screen("get_overview", other.as_object()), None);
    assert!(bridge.backend.lock().unwrap().is_none());
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn screen_normalizes_a_relative_claude_project_dir() {
    let (root, data, closed, open) = scene("project");
    let session = Session::start(&open, &data, Some("../closed"));
    let bridge = Bridge::default();
    assert_eq!(
        bridge.screen("get_overview", None),
        Some(cl_core::agents_off::refusal(&closed))
    );
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn screen_refuses_when_the_list_is_broken() {
    let (root, data, _, open) = scene("broken");
    std::fs::write(cl_core::agents_off::file(&data), "{").unwrap();
    let session = Session::start(&open, &data, None);
    let refused = Bridge::default().screen("get_overview", None).unwrap();
    assert!(refused.contains("cannot be read"), "{refused}");
    drop(session);
    let _ = std::fs::remove_dir_all(root);
}
