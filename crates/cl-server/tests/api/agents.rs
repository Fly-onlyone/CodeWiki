use super::*;

const NOTE: &str = "01-Core/demo/Math%20Module.md";
const PICTURE: &str =
    "root = Picture([f])\nf = Flow([Step(\"A number\"), Step(\"Twice the number\")])\n";

async fn the_queue_needs_the_token_and_narrows(h: &Harness, id: &str, unexplained: u64) {
    for (method, uri) in [
        ("GET", format!("/v1/repos/{id}/explanations")),
        ("GET", format!("/v1/repos/{id}/explanation?path={NOTE}")),
        ("PUT", format!("/v1/repos/{id}/explanation?path={NOTE}")),
    ] {
        let (status, _) = h
            .call(method, &uri, None, Some(json!({ "base": "" })))
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {uri}");
    }

    // What waits, narrowed to a file and to a number.
    let queue = h.get(&format!("/v1/repos/{id}/explanations")).await;
    assert_eq!(
        queue["waiting"],
        json!({ "behind": 0, "unexplained": unexplained })
    );
    assert_eq!(queue["matching"], unexplained);
    let queue = h
        .get(&format!(
            "/v1/repos/{id}/explanations?files=src/nothing.rs,%20src/math.rs&limit=1"
        ))
        .await;
    assert_eq!(queue["notes"].as_array().unwrap().len(), 1, "{queue}");
    assert!(queue["matching"].as_u64().unwrap() < unexplained, "{queue}");
    assert_eq!(queue["notes"][0]["why"], "unexplained");
    assert_eq!(queue["notes"][0]["sources"], json!(["src/math.rs"]));
    let none = h
        .get(&format!(
            "/v1/repos/{id}/explanations?folder=05-Operations/nothing"
        ))
        .await;
    assert_eq!(none["notes"], json!([]));
}

async fn the_brief_of_one_note(h: &Harness, id: &str) -> String {
    // The brief of one note.
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={NOTE}"))
        .await;
    assert_eq!(brief["path"], "01-Core/demo/Math Module.md");
    assert_eq!(brief["kind"], "concept");
    let yours: Vec<&str> = brief["yours"]
        .as_array()
        .unwrap()
        .iter()
        .map(|y| y["heading"].as_str().unwrap())
        .collect();
    // No test reaches the module, so no section about its tests is the
    // agent's to write.
    assert_eq!(yours, ["What it does", "How it works", "Gotchas"]);
    assert_eq!(brief["sources"], json!([{ "path": "src/math.rs" }]));
    assert_eq!(brief["limits"]["section_words"], 300);
    let base = brief["base"].as_str().unwrap().to_string();
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/explanation?path=_HOME.md"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = h
        .call(
            "GET",
            &format!("/v1/repos/{id}/explanation?path=No%20Such%20Note"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    base
}

async fn faults_come_back_and_a_save_goes_through(
    h: &Harness,
    id: &str,
    base: &str,
    unexplained: u64,
) {
    // Faults come back as an answer the agent can read, not as an error.
    let uri = format!("/v1/repos/{id}/explanation?path={NOTE}");
    let outcome = h
        .put(
            &uri,
            json!({
                "base": base,
                "sections": [{ "heading": "Items", "text": "Mine." }],
                "pictures": [{ "section": "Gotchas", "source": "root = Chart([])" }],
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "issues");
    assert!(
        outcome["issues"].as_array().unwrap().len() >= 2,
        "{outcome}"
    );
    let outcome = h
        .put(
            &uri,
            json!({ "base": "older", "sections": [{ "heading": "Gotchas", "text": "x" }] }),
        )
        .await;
    assert_eq!(outcome["outcome"], "changed");

    let outcome = h
        .put(
            &uri,
            json!({
                "base": base,
                "sections": [
                    { "heading": "How it works", "text": "Each helper is one multiplication, so none can fail or overflowzebra quietly." },
                    { "heading": "Gotchas", "text": "- A result above the largest number wraps in a release build." },
                ],
                "pictures": [{ "section": "How it works", "source": PICTURE }],
                "read": ["src/lib.rs"],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "saved", "{outcome}");
    assert_eq!(outcome["sections"], json!(["How it works", "Gotchas"]));
    assert_eq!(outcome["pictures"], 1);
    assert_eq!(outcome["waiting"]["unexplained"], unexplained - 1);

    let note = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    assert_eq!(note["info"]["state"], "generated");
    assert_eq!(note["info"]["explanation"], "explained");
    assert_eq!(note["info"]["explained_by"], "claude-code");
    assert_eq!(
        note["pictures"],
        json!([{ "section": "How it works", "source": PICTURE }])
    );
    assert!(
        note["text"]
            .as_str()
            .unwrap()
            .contains("wraps in a release build")
    );
    // The view for an agent has no picture.
    let cut = h
        .get(&format!("/v1/repos/{id}/note?path={NOTE}&view=agent"))
        .await;
    assert!(cut.get("pictures").is_none(), "{cut}");
    // `How it works` is the agent's now, and says what the code does not
    // say in one place: it is no longer left out.
    assert!(cut.get("left_out").is_none(), "{cut}");
    assert!(cut["text"].as_str().unwrap().contains("overflowzebra"));
    // The new words are found by a search at once.
    let hits = h
        .get(&format!("/v1/repos/{id}/search?q=overflowzebra"))
        .await;
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["key"] == "01-Core/demo/Math Module.md"),
        "{hits}"
    );
    // A hit says what its note is about, not only where the word is.
    let says = hits[0]["says"].as_str().unwrap_or_default();
    assert!(says.ends_with('.') && !says.contains("> "), "{hits}");
    // An update leaves the explained note alone.
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(report["written"], json!([]));
    assert_eq!(report["proposed"], json!([]));
    assert_eq!(report["unexplained"], unexplained - 1);
}

async fn a_changed_file_puts_the_explanation_behind(h: &Harness, id: &str) -> Value {
    // A file the agent read changes: the explanation is behind.
    let lib = fs::read_to_string(h.repo.path().join("src/lib.rs")).unwrap();
    write(
        h.repo.path(),
        "src/lib.rs",
        &format!("{lib}\n// A later line.\n"),
    );
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(
        report["behind"],
        json!(["01-Core/demo/Math Module.md"]),
        "{report}"
    );
    let queue = h.get(&format!("/v1/repos/{id}/explanations")).await;
    assert_eq!(queue["notes"][0]["why"], "behind");
    assert_eq!(queue["notes"][0]["behind"], json!(["src/lib.rs changed"]));
    let note = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    assert_eq!(note["info"]["explanation"], "behind");
    note
}

async fn an_edited_note_takes_the_explanation_as_a_proposal(h: &Harness, id: &str, note: &Value) {
    let uri = format!("/v1/repos/{id}/explanation?path={NOTE}");
    // The owner edits the note: what an agent sends now is a proposal.
    let edited = note["text"]
        .as_str()
        .unwrap()
        .replace("wraps in", "wraps around in");
    h.put(
        &format!("/v1/repos/{id}/note?path={NOTE}"),
        json!({ "text": edited }),
    )
    .await;
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={NOTE}"))
        .await;
    assert_eq!(brief["edited_by_hand"], true);
    let outcome = h
        .put(
            &uri,
            json!({
                "base": brief["base"],
                "sections": [{ "heading": "What it does", "text": "It holds the arithmetic the demo needs." }],
                "pictures": [{ "section": "What it does", "source": PICTURE }],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "proposed", "{outcome}");
    let pid = outcome["proposal"].as_str().unwrap().to_string();
    let after = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    assert_eq!(after["text"], json!(edited));
    assert_eq!(after["pictures"].as_array().unwrap().len(), 1);

    let detail = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert_eq!(detail["proposal"]["kind"], "agent");
    assert_eq!(detail["proposal"]["model"], "claude-code");
    assert_eq!(
        detail["proposal"]["reason"],
        "claude-code explained this note"
    );
    let offered: Vec<&str> = detail["pictures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["section"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["What it does", "How it works"]);
    assert!(
        detail["patch"]
            .as_str()
            .unwrap()
            .contains("+It holds the arithmetic")
    );

    let approved = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(approved["status"], "approved");
    let after = h.get(&format!("/v1/repos/{id}/note?path={NOTE}")).await;
    let text = after["text"].as_str().unwrap();
    assert!(text.contains("It holds the arithmetic") && text.contains("wraps around in"));
    assert_eq!(after["pictures"].as_array().unwrap().len(), 2);
    // The proposal sent one section and named no file it read: the other
    // sections were written from src/lib.rs, which changed since, so the
    // note is behind at once, as the next sync says too.
    assert_eq!(after["info"]["explanation"], "behind");
    assert_eq!(after["info"]["state"], "human_edited");
}

#[tokio::test]
async fn an_agent_explains_a_note_through_the_routes() {
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    let unexplained = report["unexplained"].as_u64().unwrap();
    assert!(unexplained >= 2, "{report}");

    the_queue_needs_the_token_and_narrows(&h, &id, unexplained).await;

    let base = the_brief_of_one_note(&h, &id).await;

    faults_come_back_and_a_save_goes_through(&h, &id, &base, unexplained).await;

    let note = a_changed_file_puts_the_explanation_behind(&h, &id).await;

    an_edited_note_takes_the_explanation_as_a_proposal(&h, &id, &note).await;
}

async fn notes_rev(h: &Harness) -> u64 {
    h.get("/v1/status").await["notes_rev"].as_u64().unwrap()
}

#[tokio::test]
async fn a_listed_note_is_lent_to_one_agent() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let list = format!("/v1/repos/{id}/explanations");

    // An update changes what waits.
    let after_update = notes_rev(&h).await;
    assert!(after_update > 0);

    let a = h.get(&format!("{list}?agent=a&limit=2")).await;
    let b = h.get(&format!("{list}?agent=b&limit=2")).await;
    let (a_paths, b_paths) = (paths(&a), paths(&b));
    assert_eq!(a_paths.len(), 2, "{a}");
    assert!(!b_paths.is_empty(), "{b}");
    assert!(a_paths.iter().all(|p| !b_paths.contains(p)), "{a} {b}");
    assert_eq!(b["claimed"], 2, "{b}");
    assert!(notes_rev(&h).await > after_update);

    // The same agent asking again keeps its own notes.
    let again = h.get(&format!("{list}?agent=a&limit=2")).await;
    assert_eq!(paths(&again), a_paths);

    // Every waiting note is listed, held ones marked.
    let all = h.get(&format!("{list}?all=true")).await;
    let mut marked: Vec<String> = all["notes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["claimed"] == true)
        .map(|n| n["path"].as_str().unwrap().to_string())
        .collect();
    let mut held: Vec<String> = a_paths.iter().chain(&b_paths).cloned().collect();
    marked.sort();
    held.sort();
    assert_eq!(marked, held, "{all}");

    // Bad asks.
    for query in ["all=true&agent=x", "agent=", "agent=%20%20"] {
        let (status, _) = h
            .call("GET", &format!("{list}?{query}"), Some(TOKEN), None)
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}");
    }
    let long = "x".repeat(65);
    let (status, _) = h
        .call("GET", &format!("{list}?agent={long}"), Some(TOKEN), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_vault_written_without_the_backend_moves_notes_rev() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let first = notes_rev(&h).await;

    // Another program rewrites the manifest; the length changes, so the test
    // does not depend on the clock's resolution.
    let manifest = h.repo.path().join("obsidian/.codelore/notes.jsonl");
    let mut text = std::fs::read_to_string(&manifest).unwrap();
    text.push('\n');
    std::fs::write(&manifest, text).unwrap();

    assert!(notes_rev(&h).await > first);
}

#[tokio::test]
async fn a_vault_written_after_its_list_was_read_moves_notes_rev() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    // The command line made the wiki: this backend never looked at it, and
    // no status was asked yet.
    cl_wiki::service::update_in(h.data.path(), h.repo.path()).unwrap();

    // A client reads its list first, and the status only afterwards.
    let listed = h.get(&format!("/v1/repos/{id}/notes")).await;
    assert!(!listed.as_array().unwrap().is_empty());
    let manifest = h.repo.path().join("obsidian/.codelore/notes.jsonl");
    let mut text = std::fs::read_to_string(&manifest).unwrap();
    text.push('\n');
    std::fs::write(&manifest, text).unwrap();

    // The list that client holds is older than the vault, and the count
    // says so: the read of the list is where the watch starts.
    assert!(notes_rev(&h).await > 0);
}

#[tokio::test]
async fn an_untouched_vault_leaves_notes_rev_alone() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let first = notes_rev(&h).await;
    assert_eq!(notes_rev(&h).await, first);
    assert_eq!(notes_rev(&h).await, first);
}

#[tokio::test]
async fn a_saved_note_frees_its_claim_and_moves_notes_rev() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let list = format!("/v1/repos/{id}/explanations");

    let a = h
        .get(&format!("{list}?agent=a&files=src/math.rs&limit=1"))
        .await;
    let path = paths(&a).remove(0);
    let encoded = path.replace(' ', "%20");
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={encoded}"))
        .await;
    let before = notes_rev(&h).await;
    let outcome = h
        .put(
            &format!("/v1/repos/{id}/explanation?path={encoded}&agent=a"),
            json!({
                "base": brief["base"],
                "sections": [
                    { "heading": "Gotchas", "text": "- A result above the largest number wraps in a release build." },
                ],
                "read": ["src/lib.rs"],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "saved", "{outcome}");
    assert!(notes_rev(&h).await > before);

    // The saved note waits no more, and no other note was held: no row is
    // marked. The release itself is `Claims::release`'s unit test; the test
    // below shows a claim that a submission keeps.
    let all = h.get(&format!("{list}?all=true")).await;
    assert!(!paths(&all).contains(&path), "{all}");
    assert!(
        all["notes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["claimed"].is_null()),
        "{all}"
    );
}

#[tokio::test]
async fn a_submission_with_faults_keeps_its_claim() {
    no_model_server();
    let h = Harness::new();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let list = format!("/v1/repos/{id}/explanations");

    let a = h
        .get(&format!("{list}?agent=a&files=src/math.rs&limit=1"))
        .await;
    let path = paths(&a).remove(0);
    let encoded = path.replace(' ', "%20");
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={encoded}"))
        .await;
    let outcome = h
        .put(
            &format!("/v1/repos/{id}/explanation?path={encoded}&agent=a"),
            json!({
                "base": brief["base"],
                "sections": [{ "heading": "Items", "text": "Mine." }],
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "issues", "{outcome}");

    // The note is still lent to the agent: marked in the full list, and left
    // out for another agent.
    let all = h.get(&format!("{list}?all=true")).await;
    let row = all["notes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["path"] == path.as_str())
        .unwrap_or_else(|| panic!("{path} waits: {all}"));
    assert_eq!(row["claimed"], true, "{all}");
    let b = h
        .get(&format!("{list}?agent=b&files=src/math.rs&limit=1"))
        .await;
    assert!(!paths(&b).contains(&path), "{b}");
}
