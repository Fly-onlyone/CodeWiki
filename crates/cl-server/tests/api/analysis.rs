use super::*;

async fn the_test_map_and_the_impacted_tests(h: &Harness, id: &str) {
    let map = h.get(&format!("/v1/repos/{id}/tests")).await;
    assert_eq!(map["tests_total"], 1);
    assert_eq!(map["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(map["test_files"][0]["kind"], "integration");
    // `run` in `lib.rs` uses `math.rs`, but no test calls `run`.
    assert_eq!(map["untested"], json!(["src/lib.rs", "src/net.rs"]));

    let impact = h
        .post(
            &format!("/v1/repos/{id}/impacted-tests"),
            Some(json!({ "files": ["src\\math.rs", "src/net.rs"] })),
        )
        .await;
    assert_eq!(impact["test_files"][0]["path"], "tests/math.rs");
    assert_eq!(impact["test_files"][0]["tests"], json!(["doubles"]));
    assert_eq!(
        impact["commands"],
        json!(["cargo test -p demo --test math"])
    );
    assert_eq!(impact["untested_changes"], json!(["src/net.rs"]));
    // No body: the working tree's changes are used; outside git there are none.
    let idle = h
        .post(&format!("/v1/repos/{id}/impacted-tests"), None)
        .await;
    assert_eq!(idle["test_files"], json!([]));
}

async fn coverage_is_read_stored_and_imported(h: &Harness, id: &str, root: &Path) {
    // Nothing imported yet: the report in the repository root is read.
    let found = h.get(&format!("/v1/repos/{id}/coverage")).await;
    assert_eq!(found["source"], "lcov.info");
    let coverage = h
        .post(
            &format!("/v1/repos/{id}/coverage"),
            Some(json!({ "report": "lcov.info", "limit": 5 })),
        )
        .await;
    assert_eq!(coverage["format"], "lcov");
    assert_eq!(coverage["percent"], 25.0);
    assert_eq!(coverage["least_covered"][0]["path"], "src/net.rs");
    assert_eq!(coverage["least_covered"][0]["uncovered_lines"], 3);
    // The import is stored: it survives the report file.
    fs::remove_file(root.join("lcov.info")).unwrap();
    let stored = h.get(&format!("/v1/repos/{id}/coverage?limit=1")).await;
    assert_eq!(stored["lines_found"], 4);
    let inline = h
        .post(
            &format!("/v1/repos/{id}/coverage"),
            Some(json!({ "text": "<coverage><packages><package><classes><class filename=\"src/math.rs\"><lines><line number=\"4\" hits=\"1\"/></lines></class></classes></package></packages></coverage>" })),
        )
        .await;
    assert_eq!(inline["format"], "cobertura");
    assert_eq!(inline["percent"], 100.0);
    for (body, expected) in [
        (
            json!({ "report": "../outside.info" }),
            StatusCode::BAD_REQUEST,
        ),
        (json!({ "report": "missing.info" }), StatusCode::NOT_FOUND),
        (json!({ "text": "not a report" }), StatusCode::BAD_REQUEST),
    ] {
        let (status, _) = h
            .call(
                "POST",
                &format!("/v1/repos/{id}/coverage"),
                Some(TOKEN),
                Some(body.clone()),
            )
            .await;
        assert_eq!(status, expected, "{body}");
    }
}

async fn security_findings_and_their_level(h: &Harness, id: &str) {
    let findings = h.get(&format!("/v1/repos/{id}/security")).await;
    let rules: Vec<(&str, u64)> = findings
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["rule"].as_str().unwrap(), f["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        rules,
        [("security/env-set-var", 2), ("security/unsafe-block", 3)]
    );
    assert_eq!(findings[0]["file"], "src/net.rs");
    assert_eq!(findings[0]["level"], "warning");
    // The `unsafe` block has no `// SAFETY:` comment.
    assert_eq!(findings[1]["level"], "warning");
    let errors = h.get(&format!("/v1/repos/{id}/security?level=error")).await;
    assert_eq!(errors, json!([]));
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/security?level=loud"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

async fn a_big_file_is_planned_for_a_split(h: &Harness, id: &str, root: &Path) {
    // A small healthy repository has nothing to refactor.
    assert_eq!(h.get(&format!("/v1/repos/{id}/refactor")).await, json!([]));
    let mut big = String::from("//! Big.\n");
    for i in 0..650 {
        big.push_str(&format!("pub const C{i}: u32 = {i};\n"));
    }
    write(root, "src/big.rs", &big);
    write(
        root,
        "src/lib.rs",
        "//! Demo crate.\npub mod big;\npub mod math;\npub mod net;\n\n/// Entry point.\npub fn run() -> u64 { math::double(21) }\n",
    );
    h.post(&format!("/v1/repos/{id}/reindex"), None).await;
    let plan = h.get(&format!("/v1/repos/{id}/refactor?limit=5")).await;
    assert_eq!(plan[0]["kind"], "split_file");
    assert_eq!(plan[0]["target"], "src/big.rs");
    assert!(plan[0]["steps"].as_array().unwrap().len() >= 3, "{plan}");
    assert!(plan[0]["evidence"][0].as_str().unwrap().contains("lines"));
}

#[tokio::test]
async fn analysis_routes() {
    let h = Harness::new();
    let root = h.repo.path();
    write(
        root,
        "tests/math.rs",
        "use demo::math::double;\n\n#[test]\nfn doubles() {\n    assert_eq!(double(2), 4);\n}\n",
    );
    write(
        root,
        "src/net.rs",
        "pub fn configure() {\n    std::env::set_var(\"MODE\", \"fast\");\n    let _ = unsafe { std::mem::zeroed::<u8>() };\n}\n",
    );
    write(
        root,
        "src/lib.rs",
        "//! Demo crate.\npub mod math;\npub mod net;\n\n/// Entry point.\npub fn run() -> u64 { math::double(21) }\n",
    );
    write(
        root,
        "lcov.info",
        "SF:src/math.rs\nDA:4,3\nend_of_record\nSF:src/net.rs\nDA:1,0\nDA:2,0\nDA:3,0\nend_of_record\n",
    );
    let path = root.to_string_lossy().to_string();
    let id = h.post("/v1/repos", Some(json!({ "path": path }))).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    h.post(&format!("/v1/repos/{id}/reindex"), None).await;

    the_test_map_and_the_impacted_tests(&h, &id).await;

    coverage_is_read_stored_and_imported(&h, &id, root).await;

    security_findings_and_their_level(&h, &id).await;

    a_big_file_is_planned_for_a_split(&h, &id, root).await;

    for route in ["tests", "coverage", "security", "refactor"] {
        let (status, _) = h
            .call("GET", &format!("/v1/repos/{id}/{route}"), None, None)
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{route}");
    }
}

#[tokio::test]
async fn workspace_view_and_contracts() {
    let h = Harness::new();
    let server = tempfile::tempdir().unwrap();
    let client = tempfile::tempdir().unwrap();
    let gone = tempfile::tempdir().unwrap();
    write(
        server.path(),
        "Cargo.toml",
        "[package]\nname = \"server\"\n\n[dependencies]\nserde = \"1\"\naxum = \"0.8\"\n",
    );
    write(server.path(), "src/lib.rs", "pub mod api;\n");
    write(
        server.path(),
        "src/api.rs",
        "pub fn routes() -> Router {\n    let api = Router::new()\n        .route(\"/items\", get(list).post(add))\n        .route(\"/items/{id}\", get(read))\n        .route(\"/export\", get(export));\n    Router::new().nest(\"/v1\", api)\n}\n",
    );
    write(
        client.path(),
        "Cargo.toml",
        "[package]\nname = \"client\"\n\n[dependencies]\nserde = \"1\"\nureq = \"3\"\n",
    );
    write(
        client.path(),
        "src/main.rs",
        "fn main() {\n    let id = 7;\n    get(\"/v1/items\");\n    get(&format!(\"/v1/items/{id}?full=1\"));\n    get(\"/v1/reports/daily\");\n}\n",
    );
    let (server_id, server_name) = h.register(server.path()).await;
    let (client_id, client_name) = h.register(client.path()).await;
    let (gone_id, gone_name) = h.register(gone.path()).await;
    drop(gone);

    let view = h.get("/v1/workspace").await;
    let repos = view["repos"].as_array().unwrap();
    assert_eq!(repos.len(), 3, "{view}");
    let entry = |id: &str| repos.iter().find(|r| r["id"] == id).unwrap();
    let s = entry(&server_id);
    assert_eq!(s["name"], server_name.as_str());
    assert_eq!(s["files"], 3);
    assert!(s["symbols"].as_u64().unwrap() >= 1, "{s}");
    assert_eq!(s["notes"], 0);
    assert_eq!(s["pending_proposals"], 0);
    assert_eq!(s["stale"], false);
    assert!(s["hotspots"].as_array().unwrap().len() <= 3);
    assert!(s.get("error").is_none(), "{s}");
    // A repository whose folder is gone is listed, not fatal.
    let g = entry(&gone_id);
    assert!(g["error"].as_str().unwrap().contains("not found"), "{g}");
    assert_eq!(g["files"], 0);

    let shared = view["shared_dependencies"].as_array().unwrap();
    assert_eq!(shared.len(), 1, "{view}");
    assert_eq!(shared[0]["name"], "serde");
    let mut users: Vec<&str> = shared[0]["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r.as_str().unwrap())
        .collect();
    users.sort_unstable();
    let mut expected = [server_name.as_str(), client_name.as_str()];
    expected.sort_unstable();
    assert_eq!(users, expected);

    let own = h.get(&format!("/v1/repos/{server_id}/contracts")).await;
    let provided: Vec<(&str, &str, u64)> = own["provided"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["method"].as_str().unwrap(),
                p["path"].as_str().unwrap(),
                p["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        provided,
        [
            ("GET", "/v1/items", 3),
            ("POST", "/v1/items", 3),
            ("GET", "/v1/items/{id}", 4),
            ("GET", "/v1/export", 5),
        ]
    );
    assert_eq!(own["provided"][0]["file"], "src/api.rs");
    assert_eq!(own["consumed"], json!([]));
    let calls = h.get(&format!("/v1/repos/{client_id}/contracts")).await;
    assert_eq!(calls["consumed"].as_array().unwrap().len(), 3, "{calls}");
    assert_eq!(calls["consumed"][1]["path"], "/v1/items/{id}");
    assert_eq!(calls["consumed"][1]["line"], 4);

    let all = h.get("/v1/workspace/contracts").await;
    let matched: Vec<(&str, usize)> = all["matched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["path"].as_str().unwrap(),
                l["providers"].as_array().unwrap().len(),
            )
        })
        .collect();
    assert_eq!(matched, [("/v1/items", 2), ("/v1/items/{id}", 1)], "{all}");
    assert_eq!(all["matched"][0]["repo"], client_name.as_str());
    assert_eq!(
        all["matched"][0]["providers"][0]["repo"],
        server_name.as_str()
    );
    assert_eq!(all["unprovided"].as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all["unprovided"][0]["path"], "/v1/reports/daily");
    assert_eq!(all["unconsumed"].as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all["unconsumed"][0]["path"], "/v1/export");
    assert_eq!(all["errors"].as_array().unwrap().len(), 1, "{all}");
    assert_eq!(all["errors"][0]["repo"], gone_name.as_str());

    for uri in [
        "/v1/workspace".to_string(),
        "/v1/workspace/contracts".to_string(),
        format!("/v1/repos/{server_id}/contracts"),
    ] {
        let (status, _) = h.call("GET", &uri, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
    }
    let (status, _) = h
        .call("GET", "/v1/repos/unknown/contracts", Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
