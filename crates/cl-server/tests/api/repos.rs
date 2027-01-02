use super::*;

#[tokio::test]
async fn health_is_open_and_everything_else_needs_the_token() {
    let h = Harness::new();
    let (status, body) = h.call("GET", "/v1/health", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    for token in [None, Some("wrong"), Some("")] {
        let (status, _) = h.call("GET", "/v1/repos", token, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
    }
    let (status, body) = h.call("GET", "/v1/repos", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));
}

#[tokio::test]
async fn shutdown_needs_the_token() {
    let h = Harness::new();
    for token in [None, Some("wrong")] {
        let (status, _) = h.call("POST", "/v1/shutdown", token, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
    }
    let (status, body) = h.call("POST", "/v1/shutdown", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body["status"], "stopping");
}

#[tokio::test]
async fn a_bridge_of_codewiki_is_counted_by_its_old_header() {
    let h = Harness::new();
    assert_eq!(
        h.get("/v1/status").await["bridge"]["last_call"],
        Value::Null
    );
    assert_eq!(h.call_as_legacy_bridge("/v1/repos").await, StatusCode::OK);
    assert!(
        h.get("/v1/status").await["bridge"]["last_call"]
            .as_u64()
            .is_some()
    );
}

#[tokio::test]
async fn backend_status_needs_the_token_and_counts_only_bridge_calls() {
    let h = Harness::new();
    for token in [None, Some("wrong")] {
        let (status, _) = h.call("GET", "/v1/status", token, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{token:?}");
    }
    let status = h.get("/v1/status").await;
    assert_eq!(status["version"], cl_core::VERSION);
    assert_eq!(status["updates"], json!([]));
    assert_eq!(status["bridge"]["last_call"], Value::Null);
    assert!(status["now"].as_u64().unwrap() > 0);

    // The app's own calls, a client with another name, and a bridge without
    // the token are not bridge calls.
    h.get("/v1/repos").await;
    let (code, _) = h
        .call_as("GET", "/v1/repos", Some(TOKEN), Some("app"), None)
        .await;
    assert_eq!(code, StatusCode::OK);
    let (code, _) = h
        .call_as(
            "GET",
            "/v1/repos",
            Some("wrong"),
            Some(cl_core::MCP_CLIENT),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::UNAUTHORIZED);
    // Nor is the health check a bridge makes before each call: it is open.
    let (code, _) = h
        .call_as("GET", "/v1/health", None, Some(cl_core::MCP_CLIENT), None)
        .await;
    assert_eq!(code, StatusCode::OK);
    assert_eq!(
        h.get("/v1/status").await["bridge"]["last_call"],
        Value::Null
    );

    let (code, _) = h
        .call_as(
            "GET",
            "/v1/repos",
            Some(TOKEN),
            Some(cl_core::MCP_CLIENT),
            None,
        )
        .await;
    assert_eq!(code, StatusCode::OK);
    let status = h.get("/v1/status").await;
    let last_call = status["bridge"]["last_call"].as_u64().unwrap();
    assert!(last_call > 0);
    assert!(last_call <= status["now"].as_u64().unwrap());

    // The health check stays as it was: open, and with nothing added.
    let (_, health) = h.call("GET", "/v1/health", None, None).await;
    assert_eq!(
        health,
        json!({ "status": "ok", "name": "codelore", "version": cl_core::VERSION })
    );
}

#[tokio::test]
async fn an_update_shows_in_the_status_only_while_it_runs() {
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(h.get("/v1/status").await["updates"], json!([]));
    // One that fails is over too.
    let (code, _) = h
        .call("POST", "/v1/repos/unknown/update", Some(TOKEN), None)
        .await;
    assert_eq!(code, StatusCode::NOT_FOUND);
    assert_eq!(h.get("/v1/status").await["updates"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_route_ends_serve() {
    no_model_server();
    let data = tempfile::tempdir().unwrap();
    let config = ServerConfig {
        data_dir: data.path().to_path_buf(),
        token: TOKEN.into(),
        webhook_secret: None,
        settings_writable: true,
        env: no_env,
        host: host(),
    };
    let (bound_tx, bound_rx) = std::sync::mpsc::channel();
    let server = tokio::spawn(cl_server::serve(
        config,
        "127.0.0.1:0".parse().unwrap(),
        move |addr| {
            bound_tx.send(addr).unwrap();
            Ok(())
        },
        // Never resolves: only the route can stop the server.
        std::future::pending(),
    ));
    let addr = tokio::task::spawn_blocking(move || bound_rx.recv().unwrap())
        .await
        .unwrap();

    let reply = tokio::task::spawn_blocking(move || {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(addr).unwrap();
        write!(
            stream,
            "POST /v1/shutdown HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {TOKEN}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        reply
    })
    .await
    .unwrap();
    assert!(reply.starts_with("HTTP/1.1 202"), "{reply}");

    let ended = tokio::time::timeout(std::time::Duration::from_secs(10), server).await;
    assert!(
        matches!(ended, Ok(Ok(Ok(())))),
        "serve did not end: {ended:?}"
    );
}

#[tokio::test]
async fn the_repository_list_says_whether_each_folder_is_there() {
    let h = Harness::new();
    let gone = tempfile::tempdir().unwrap();
    let (here_id, _) = h.register(h.repo.path()).await;
    let (gone_id, _) = h.register(gone.path()).await;
    drop(gone);

    let listed = h.get("/v1/repos").await;
    let present = |id: &str| {
        listed
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap_or_else(|| panic!("{id} is not listed: {listed}"))["present"]
            .clone()
    };
    assert_eq!(present(&here_id), json!(true));
    assert_eq!(present(&gone_id), json!(false));
    // The flag is worked out per request, never stored.
    let stored = fs::read_to_string(h.data.path().join("repos.json")).unwrap();
    assert!(!stored.contains("present"), "{stored}");

    let (status, _) = h
        .call("DELETE", &format!("/v1/repos/{gone_id}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let listed = h.get("/v1/repos").await;
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed[0]["id"], json!(here_id));
}

#[tokio::test]
async fn a_line_from_a_newer_version_does_not_hide_the_other_notes() {
    let h = Harness::new();
    let path = h.repo.path().to_string_lossy().to_string();
    let repo = h.post("/v1/repos", Some(json!({ "path": path }))).await;
    let id = repo["id"].as_str().unwrap().to_string();
    h.post(&format!("/v1/repos/{id}/update"), None).await;

    // A newer CodeLore wrote a note of a kind this version does not know.
    let jsonl = h.repo.path().join("obsidian/.codelore/notes.jsonl");
    let text = fs::read_to_string(&jsonl).unwrap();
    let first = text.lines().next().unwrap();
    let future = first.replacen(r#""id":""#, r#""id":"future-"#, 1);
    let future = future.replacen(r#""kind":""#, r#""kind":"future_"#, 1);
    assert_ne!(future, first);
    fs::write(&jsonl, format!("{text}{future}\n")).unwrap();

    let (status, notes) = h
        .call("GET", &format!("/v1/repos/{id}/notes"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{notes}");
    let paths: Vec<&str> = notes
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap())
        .collect();
    assert!(paths.contains(&"_HOME.md"), "{paths:?}");
}

async fn the_note_reads_whole_and_cut_and_by_name(h: &Harness, id: &str) -> Value {
    let note = h
        .get(&format!(
            "/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"
        ))
        .await;
    assert!(
        note["text"]
            .as_str()
            .unwrap()
            .contains("> Arithmetic helpers.")
    );
    assert_eq!(note["info"]["state"], "generated");
    // The whole note is the default: the app saves what it reads.
    assert!(note.get("left_out").is_none(), "{note}");
    // A coding agent asks for the note without its walk-through of calls.
    let cut = h
        .get(&format!(
            "/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md&view=agent"
        ))
        .await;
    let whole = note["text"].as_str().unwrap();
    let agent = cut["text"].as_str().unwrap();
    assert!(agent.contains("> Arithmetic helpers.") && agent.contains("## See also"));
    assert!(!agent.contains("## How it works"), "{agent}");
    if whole.contains("## How it works") {
        assert_eq!(cut["left_out"], json!(["How it works"]));
    } else {
        assert_eq!(agent, whole);
    }
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/note?path=math%20module&view=short"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // Notes can also be fetched by name.
    assert_eq!(
        h.get(&format!("/v1/repos/{id}/note?path=math%20module"))
            .await["info"]["path"],
        "01-Core/demo/Math Module.md"
    );

    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/note?path=../../Cargo.toml"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    note
}

async fn the_repository_answers_what_is_asked_of_it(h: &Harness, id: &str) {
    let hits = h.get(&format!("/v1/repos/{id}/search?q=doubles")).await;
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|x| x["key"] == "demo::math::double"),
        "{hits}"
    );
    // Text mode matches the start of words and embeds nothing: a word typed
    // half-way finds the symbol, another form of the word does not. (The
    // default mode finds that form through the word-form embedder, but the
    // embedder is one slot for the whole process, which other tests of this
    // file change while this one runs, so that is not asserted here.)
    let found = |hits: &Value| {
        hits.as_array()
            .unwrap()
            .iter()
            .any(|x| x["key"] == "demo::math::double")
    };
    let typed = h
        .get(&format!("/v1/repos/{id}/search?q=doub&mode=text"))
        .await;
    assert!(found(&typed), "{typed}");
    let other_form = h
        .get(&format!("/v1/repos/{id}/search?q=doubling&mode=text"))
        .await;
    assert!(!found(&other_form), "{other_form}");
    // The text typed as a note's title lists that note first.
    let titled = h
        .get(&format!("/v1/repos/{id}/search?q=math%20module&mode=text"))
        .await;
    assert_eq!(titled[0]["key"], "01-Core/demo/Math Module.md", "{titled}");
    // The default mode, which merges in the embedder's matches, keeps it first.
    let hybrid = h
        .get(&format!("/v1/repos/{id}/search?q=Math%20Module"))
        .await;
    assert_eq!(hybrid[0]["key"], "01-Core/demo/Math Module.md", "{hybrid}");
    // A search of no one kind answers with every kind that matches.
    let mixed = h
        .get(&format!("/v1/repos/{id}/search?q=math&mode=text"))
        .await;
    for kind in ["note", "symbol", "file"] {
        assert!(
            mixed.as_array().unwrap().iter().any(|x| x["kind"] == kind),
            "no {kind} in {mixed}"
        );
    }

    let symbol = h.get(&format!("/v1/repos/{id}/symbol?name=double")).await;
    assert_eq!(symbol["symbol"]["qualified"], "demo::math::double");
    assert_eq!(symbol["used_by"][0]["qualified"], "demo::run");

    let context = h
        .get(&format!("/v1/repos/{id}/context?target=src/math.rs"))
        .await;
    assert_eq!(context["type"], "file");
    assert!(
        context["notes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n == "01-Core/demo/Math Module.md")
    );

    let chain = h
        .get(&format!("/v1/repos/{id}/path?from=run&to=double"))
        .await;
    assert_eq!(chain, json!(["demo::run", "demo::math::double"]));

    let graph = h.get(&format!("/v1/repos/{id}/graph")).await;
    assert!(graph["nodes"].as_array().unwrap().len() >= 4);
    assert_eq!(graph["edges"].as_array().unwrap().len(), 1);

    let answer = h
        .post(
            &format!("/v1/repos/{id}/ask"),
            Some(json!({ "question": "arithmetic helpers" })),
        )
        .await;
    assert!(
        answer["answer"].as_str().unwrap().contains("Math Module"),
        "{answer}"
    );
}

async fn an_edited_note_is_proposed_and_approved(h: &Harness, id: &str, note: &Value) {
    // Edit a note through the API, change its source, and review the proposal.
    let edited = note["text"].as_str().unwrap().to_string() + "\n## Gotchas\n\n- Mine.\n";
    let (status, _) = h
        .call(
            "PUT",
            &format!("/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"),
            Some(TOKEN),
            Some(json!({ "text": edited })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    write(
        h.repo.path(),
        "src/math.rs",
        "//! Arithmetic helpers for the demo.\n\n/// Doubles a number.\npub fn double(x: u64) -> u64 { x * 2 }\n",
    );
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(report["proposed"], json!(["01-Core/demo/Math Module.md"]));

    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    let pid = proposals[0]["id"].as_str().unwrap().to_string();
    let detail = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert!(detail["patch"].as_str().unwrap().contains("for the demo"));

    let approved = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(approved["status"], "approved");
    let after = h
        .get(&format!(
            "/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"
        ))
        .await;
    assert!(after["text"].as_str().unwrap().contains("for the demo"));
    // Approval settles the note: the next update proposes nothing.
    let quiet = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(quiet["proposed"], json!([]));
}

#[tokio::test]
async fn full_repository_flow() {
    let h = Harness::new();
    let path = h.repo.path().to_string_lossy().to_string();

    let (status, _) = h
        .call(
            "POST",
            "/v1/repos",
            Some(TOKEN),
            Some(json!({ "path": "Z:/does/not/exist" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let repo = h.post("/v1/repos", Some(json!({ "path": path }))).await;
    let id = repo["id"].as_str().unwrap().to_string();
    // Adding twice is idempotent.
    assert_eq!(
        h.post("/v1/repos", Some(json!({ "path": path }))).await["id"],
        id
    );
    assert_eq!(h.get("/v1/repos").await.as_array().unwrap().len(), 1);

    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert!(report["written"].as_array().unwrap().len() >= 4, "{report}");
    assert_eq!(report["link_rate"], 1.0);

    let status = h.get(&format!("/v1/repos/{id}/status")).await;
    assert_eq!(status["files"], 3);
    assert!(status["symbols"].as_u64().unwrap() >= 4);

    let notes = h.get(&format!("/v1/repos/{id}/notes")).await;
    let paths: Vec<&str> = notes
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["path"].as_str().unwrap())
        .collect();
    assert!(
        paths.contains(&"_HOME.md") && paths.contains(&"01-Core/demo/Math Module.md"),
        "{paths:?}"
    );

    let note = the_note_reads_whole_and_cut_and_by_name(&h, &id).await;

    the_repository_answers_what_is_asked_of_it(&h, &id).await;

    an_edited_note_is_proposed_and_approved(&h, &id, &note).await;

    let (status, _) = h
        .call("DELETE", &format!("/v1/repos/{id}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = h
        .call("GET", &format!("/v1/repos/{id}/status"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        h.repo.path().join("obsidian/_HOME.md").exists(),
        "removing a repo keeps its vault"
    );
}

#[tokio::test]
async fn a_note_whose_file_is_gone_is_not_found_not_a_failure() {
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    // The file goes while its entry stays, until the next sync.
    fs::remove_file(h.repo.path().join("obsidian/01-Core/demo/Math Module.md")).unwrap();
    let (status, body) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/note?path=01-Core/demo/Math%20Module.md"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    let error = body["error"].as_str().unwrap();
    assert!(error.contains("Math Module.md"), "{error}");
    assert!(error.contains("gone"), "{error}");
}

#[tokio::test]
async fn test_routes_name_the_suite_note() {
    let h = Harness::new();
    let root = h.repo.path();
    write(
        root,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;

    let meta = cl_vault::VaultMeta::load(&root.join("obsidian")).unwrap();
    let suite = meta
        .notes
        .values()
        .find(|entry| entry.id.starts_with("suite:"))
        .expect("the sync wrote a suite note")
        .path
        .clone();

    let map = h.get(&format!("/v1/repos/{id}/tests")).await;
    assert_eq!(map["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(map["test_files"][0]["note"], suite.as_str());

    let impact = h
        .post(
            &format!("/v1/repos/{id}/impacted-tests"),
            Some(json!({ "files": ["src/math.rs"] })),
        )
        .await;
    assert_eq!(impact["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(impact["test_files"][0]["note"], suite.as_str());
}

#[tokio::test]
async fn test_routes_without_a_suite_note_have_no_note_key() {
    let h = Harness::new();
    let root = h.repo.path();
    write(
        root,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    // Never synced: the repository has no vault.
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/reindex"), None).await;
    let map = h.get(&format!("/v1/repos/{id}/tests")).await;
    assert_eq!(map["test_files"][0]["path"], "tests/math.rs");
    assert!(map["test_files"][0].get("note").is_none(), "{map}");
    let impact = h
        .post(
            &format!("/v1/repos/{id}/impacted-tests"),
            Some(json!({ "files": ["src/math.rs"] })),
        )
        .await;
    assert_eq!(impact["test_files"][0]["path"], "tests/math.rs");
    assert!(impact["test_files"][0].get("note").is_none(), "{impact}");
}

#[tokio::test]
async fn a_linked_worktree_is_filed_under_its_repository_and_forgotten_when_gone() {
    let h = Harness::new();
    let main = h.repo.path();
    git(main, &["init", "-q", "-b", "main"]);
    git(main, &["add", "-A"]);
    git(main, &["commit", "-q", "-m", "first"]);
    let (main_id, _) = h.register(main).await;

    let side = tempfile::tempdir().unwrap();
    let linked = side.path().join("ui-port");
    git(
        main,
        &[
            "worktree",
            "add",
            "-q",
            linked.to_str().unwrap(),
            "-b",
            "side",
        ],
    );
    // As when an agent that works in the worktree calls a tool.
    let entry = h
        .post(
            "/v1/repos",
            Some(json!({ "path": linked.to_string_lossy() })),
        )
        .await;
    assert_eq!(entry["worktree_of"], json!(main_id), "{entry}");
    let id = entry["id"].as_str().unwrap().to_string();
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let index = h.data.path().join("index").join(format!("{id}.db"));
    assert!(index.exists());

    let listed = h.get("/v1/repos").await;
    let of = |listed: &Value, id: &str| {
        listed
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .cloned()
    };
    assert_eq!(of(&listed, &id).unwrap()["worktree_of"], json!(main_id));
    // The repository itself is no worktree, and says nothing of one.
    assert!(of(&listed, &main_id).unwrap().get("worktree_of").is_none());

    // The worktree is removed: its entry and its index go with it.
    fs::remove_dir_all(&linked).unwrap();
    let listed = h.get("/v1/repos").await;
    assert!(of(&listed, &id).is_none(), "{listed}");
    assert!(of(&listed, &main_id).is_some());
    // The index goes as soon as nothing holds it open: the job that embeds
    // after an update may still, for a moment. Each listing tries again.
    for _ in 0..100 {
        if !index.exists() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        h.get("/v1/repos").await;
    }
    assert!(!index.exists());
    let (status, _) = h
        .call("GET", &format!("/v1/repos/{id}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_repository_whose_folder_is_gone_is_left_out_of_the_status() {
    let h = Harness::new();
    let gone = tempfile::tempdir().unwrap();
    let (id, _) = h.register(gone.path()).await;
    let status = h.get("/v1/status").await;
    assert_eq!(status["proposals"][&id], 0);
    assert_eq!(status["pending"][&id], json!([]));
    drop(gone);
    let (status, body) = h.call("GET", "/v1/status", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["proposals"], json!({}));
    assert_eq!(body["pending"], json!({}));
}

#[tokio::test]
async fn a_folder_moves_behind_the_scenes_and_the_list_of_notes_says_so() {
    let h = Harness::new();
    write(
        h.repo.path(),
        "benches/draw.rs",
        "//! Times drawing.\nfn main() {}\n",
    );
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let list = format!("/v1/repos/{id}/notes");
    let place = format!("/v1/repos/{id}/backstage");
    let behind = |notes: &Value| -> Vec<String> {
        notes
            .as_array()
            .unwrap()
            .iter()
            .filter(|note| note["backstage"] == true)
            .map(|note| note["path"].as_str().unwrap().to_string())
            .collect()
    };
    let notes = h.get(&list).await;
    assert!(behind(&notes).is_empty(), "{notes}");
    let rev = h.get("/v1/status").await["notes_rev"].clone();

    h.put(&place, json!({ "folder": "01-Core/demo", "behind": true }))
        .await;
    let notes = h.get(&list).await;
    assert!(
        behind(&notes).contains(&"01-Core/demo/demo.md".to_string()),
        "{notes}"
    );
    // Another window of the app reads its list again.
    assert_ne!(h.get("/v1/status").await["notes_rev"], rev);

    h.put(&place, json!({ "folder": "01-Core/demo", "behind": false }))
        .await;
    assert!(behind(&h.get(&list).await).is_empty());
    let body = json!({ "folder": "../elsewhere", "behind": true });
    let (code, _) = h.call("PUT", &place, Some(TOKEN), Some(body)).await;
    assert_eq!(code, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_agent_writes_the_features_and_the_app_reads_them() {
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let features = format!("/v1/repos/{id}/features");
    let view = h.get(&features).await;
    assert_eq!(view["listed"], false);
    assert_eq!(
        view["packages"][0]["note"], "01-Core/demo/demo.md",
        "{view}"
    );

    let brief = h.get(&format!("{features}/brief")).await;
    assert_eq!(brief["base"], "none");
    assert_eq!(brief["packages"][0]["folder"], "01-Core/demo", "{brief}");
    let folder = h
        .get(&format!("{features}/brief?folder=01-Core/demo"))
        .await;
    assert!(
        folder["folder_notes"]
            .as_array()
            .is_some_and(|n| !n.is_empty())
    );

    let rev = h.get("/v1/status").await["notes_rev"].clone();
    let list = |name: &str| {
        json!({
            "base": "none",
            "model": "claude-code",
            "project": { "name": "A Demo", "says": "Shows how it goes." },
            "features": [{
                "name": name,
                "says": "Does one thing.",
                "members": ["01-Core/demo"],
            }],
        })
    };
    let refused = h.put(&features, list("demo")).await;
    assert_eq!(refused["outcome"], "issues", "{refused}");
    assert_eq!(h.get("/v1/status").await["notes_rev"], rev);
    let saved = h.put(&features, list("One Thing")).await;
    assert_eq!(saved["outcome"], "saved", "{saved}");
    assert_ne!(h.get("/v1/status").await["notes_rev"], rev);

    let view = h.get(&features).await;
    assert_eq!(view["listed"], true);
    assert_eq!(view["name"], "A Demo");
    assert_eq!(view["features"][0]["name"], "One Thing");
    // The overview of an agent has it before the next sync.
    let overview = h.get(&format!("/v1/repos/{id}/overview")).await;
    assert_eq!(overview["features"][0]["name"], "One Thing", "{overview}");
}
