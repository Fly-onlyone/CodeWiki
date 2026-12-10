use super::*;

/// A registered, explained repository with three pending proposals: two that
/// can be approved, on notes the wiki wrote, and one on a new note that is
/// written by hand afterwards, which supersedes it.
async fn repo_with_proposals(h: &Harness) -> (String, Vec<String>) {
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let vault = h.repo.path().join("obsidian");
    let meta = cw_vault::VaultMeta::load(&vault).unwrap();
    let mut ids = Vec::new();
    for (n, (note_id, entry)) in meta.notes.iter().take(2).enumerate() {
        let current = fs::read_to_string(vault.join(&entry.path)).unwrap();
        let proposed = format!("{current}\nZebrafish {n} wrote this.\n");
        let p = cw_vault::proposal::create(
            &vault,
            note_id,
            &entry.path,
            &current,
            &proposed,
            &format!("inputhash{n:04}"),
            "test",
        )
        .unwrap();
        ids.push(p.id);
    }
    assert_eq!(ids.len(), 2, "the wiki wrote at least two notes");
    let p = cw_vault::proposal::create(
        &vault,
        "extra",
        "01-Core/Extra.md",
        "",
        "# Extra\n",
        "inputhash0009",
        "test",
    )
    .unwrap();
    write(&vault, "01-Core/Extra.md", "# Extra\n\nWritten by hand.\n");
    ids.push(p.id);
    (id, ids)
}

#[tokio::test]
async fn the_status_counts_pending_proposals_per_repository() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let status = h.get("/v1/status").await;
    assert_eq!(status["proposals"][&id], 3, "{status}");
    // And which they are, in the order of the queue.
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(status["pending"][&id], json!(sorted), "{status}");

    h.post(&format!("/v1/repos/{id}/proposals/{}/reject", ids[0]), None)
        .await;
    let status = h.get("/v1/status").await;
    assert_eq!(status["proposals"][&id], 2);
    sorted.retain(|known| known != &ids[0]);
    assert_eq!(status["pending"][&id], json!(sorted), "{status}");
}

/// A proposal that takes the place of a pending one for the same note leaves
/// the count as it was. The ids tell the app that there is news.
#[tokio::test]
async fn the_status_names_a_proposal_that_replaced_another() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let before = h.get("/v1/status").await;
    assert_eq!(before["proposals"][&id], 3);

    let vault = h.repo.path().join("obsidian");
    let old = cw_vault::proposal::get(&vault, &ids[0]).unwrap();
    let current = fs::read_to_string(vault.join(&old.note_path)).unwrap();
    let newer = cw_vault::proposal::create(
        &vault,
        &old.note_id,
        &old.note_path,
        &current,
        &format!("{current}\nA newer text.\n"),
        "replacement0001",
        "test",
    )
    .unwrap();
    assert_ne!(newer.id, ids[0]);

    let after = h.get("/v1/status").await;
    assert_eq!(after["proposals"][&id], 3, "{after}");
    let pending: Vec<&str> = after["pending"][&id]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(pending.contains(&newer.id.as_str()), "{after}");
    assert!(!pending.contains(&ids[0].as_str()), "{after}");
    assert_ne!(after["pending"], before["pending"]);
}

#[tokio::test]
async fn a_retire_proposal_is_approved_with_notes_left_out() {
    let h = Harness::new();
    let root = h.repo.path();
    let vault = root.join("obsidian");
    for name in ["Quokka", "Wombat"] {
        write(
            root,
            &format!("legacy/{name}.cfg"),
            "mode = old\nretries = 3\n",
        );
        write(
            &vault,
            &format!("06-Notes/{name} Settings.md"),
            &format!(
                "---\ntags: [notes]\n---\n\n# {name} Settings\n\n> Mine, about the {name}.\n\n## Source\n\n- `legacy/{name}.cfg`\n"
            ),
        );
    }
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "code and wiki"]);
    fs::remove_dir_all(root.join("legacy")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "retire legacy"]);

    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    assert_eq!(
        report["retire"],
        json!(["06-Notes/Quokka Settings.md", "06-Notes/Wombat Settings.md"]),
        "{report}"
    );
    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    let retire: Vec<&Value> = proposals
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["kind"] == "retire")
        .collect();
    assert_eq!(retire.len(), 1, "{proposals}");
    assert_eq!(retire[0]["retire"].as_array().unwrap().len(), 2);
    let pid = retire[0]["id"].as_str().unwrap();
    let detail = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert!(
        detail["proposed"]
            .as_str()
            .unwrap()
            .contains("`legacy/Quokka.cfg` is gone"),
        "{detail}"
    );

    // Only a retire proposal takes notes to keep.
    let done = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/approve"),
            Some(json!({ "keep": ["06-Notes/Wombat Settings.md"] })),
        )
        .await;
    assert_eq!(done["status"], "approved", "{done}");
    assert!(!vault.join("06-Notes/Quokka Settings.md").exists());
    assert!(vault.join("06-Notes/Wombat Settings.md").exists());
    // The index follows: the deleted note is found no more.
    let hits = h
        .get(&format!("/v1/repos/{id}/search?q=quokka&kind=note"))
        .await;
    assert!(hits.as_array().unwrap().is_empty(), "{hits}");
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);

    let (status, body) = h
        .call(
            "POST",
            &format!("/v1/repos/{id}/proposals/{pid}/approve"),
            Some(TOKEN),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn deciding_several_proposals_approves_what_it_can() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let uri = format!("/v1/repos/{id}/proposals/decide");
    let answer = h
        .post(&uri, Some(json!({ "decision": "approve", "ids": ids })))
        .await;
    let results = answer["results"].as_array().unwrap();
    assert_eq!(results.len(), 3, "{answer}");
    for (result, wanted) in results.iter().zip(&ids) {
        assert_eq!(result["id"], json!(wanted));
    }
    assert_eq!(results[0]["ok"], true);
    assert_eq!(results[1]["ok"], true);
    assert!(results[0]["note_path"].as_str().unwrap().ends_with(".md"));
    assert_eq!(results[2]["ok"], false);
    assert!(
        results[2]["error"]
            .as_str()
            .unwrap()
            .contains("changed since"),
        "{answer}"
    );

    // The index was refreshed: the written text is found.
    let hits = h
        .get(&format!("/v1/repos/{id}/search?q=zebrafish&kind=note"))
        .await;
    assert!(!hits.as_array().unwrap().is_empty(), "{hits}");
    // All three are decided, the superseded one included.
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);

    // Deciding again gives a reason for each, not a failure.
    let again = h
        .post(&uri, Some(json!({ "decision": "reject", "ids": [ids[0]] })))
        .await;
    assert_eq!(again["results"][0]["ok"], false);
    assert!(
        again["results"][0]["error"]
            .as_str()
            .unwrap()
            .contains("not pending")
    );
}

#[tokio::test]
async fn deciding_several_proposals_rejects_them() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let mut named = ids.clone();
    named.push("no-such-proposal".into());
    let answer = h
        .post(
            &format!("/v1/repos/{id}/proposals/decide"),
            Some(json!({ "decision": "reject", "ids": named })),
        )
        .await;
    let ok: Vec<bool> = answer["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["ok"].as_bool().unwrap())
        .collect();
    // A rejection needs no note, so the superseded-to-be one goes through.
    assert_eq!(ok, [true, true, true, false], "{answer}");
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
}

#[tokio::test]
async fn deciding_needs_ids_and_a_known_decision() {
    let h = Harness::new();
    let (id, ids) = repo_with_proposals(&h).await;
    let uri = format!("/v1/repos/{id}/proposals/decide");
    for body in [
        json!({ "decision": "approve", "ids": [] }),
        json!({ "decision": "maybe", "ids": ids }),
    ] {
        let (status, answer) = h.call("POST", &uri, Some(TOKEN), Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert!(answer["error"].is_string());
    }
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 3);
}

#[tokio::test]
async fn approve_everything_approves_what_an_update_queues() {
    let h = Harness::new();
    cw_core::proposal_review::save_in(h.data.path(), cw_core::proposal_review::Mode::ApproveAll)
        .unwrap();
    let id = repo_with_a_hand_edited_note(&h).await;
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    // What was applied at once does not count as waiting.
    assert_eq!(report["proposed"], json!([]), "{report}");
    assert_eq!(
        report["approved"],
        json!(["01-Core/demo/Math Module.md"]),
        "{report}"
    );

    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    assert_eq!(proposals[0]["status"], "approved", "{proposals}");
    assert_eq!(proposals[0]["decided_by"], "approve everything");
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    let text = note["text"].as_str().unwrap();
    assert!(
        text.contains("for the demo") && text.contains("Mine."),
        "{text}"
    );
    // The search sees what the approval wrote.
    let hits = h.get(&format!("/v1/repos/{id}/search?q=Gotchas")).await;
    assert!(
        hits.as_array()
            .unwrap()
            .iter()
            .any(|hit| hit["key"] == "01-Core/demo/Math Module.md"),
        "{hits}"
    );
}

#[tokio::test]
async fn without_approve_everything_an_update_leaves_the_proposal_waiting() {
    for mode in [
        cw_core::proposal_review::Mode::Ask,
        cw_core::proposal_review::Mode::Auto,
    ] {
        let h = Harness::new();
        cw_core::proposal_review::save_in(h.data.path(), mode).unwrap();
        let id = repo_with_a_hand_edited_note(&h).await;
        h.post(&format!("/v1/repos/{id}/update"), None).await;
        assert_eq!(h.get("/v1/status").await["proposals"][&id], 1, "{mode:?}");
    }
}

#[tokio::test]
async fn an_agent_submission_that_waits_is_not_marked_approved() {
    for mode in [
        cw_core::proposal_review::Mode::Ask,
        cw_core::proposal_review::Mode::Auto,
    ] {
        let h = Harness::new();
        cw_core::proposal_review::save_in(h.data.path(), mode).unwrap();
        let (id, _) = h.register(h.repo.path()).await;
        h.post(&format!("/v1/repos/{id}/update"), None).await;
        let note = h
            .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
            .await;
        let edited = note["text"].as_str().unwrap().to_string() + "\n## Gotchas\n\n- Mine.\n";
        h.put(
            &format!("/v1/repos/{id}/note?path={MATH_NOTE}"),
            json!({ "text": edited }),
        )
        .await;
        let brief = h
            .get(&format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"))
            .await;
        let outcome = h
            .put(
                &format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"),
                json!({
                    "base": brief["base"],
                    "sections": [{ "heading": "What it does", "text": "It holds the arithmetic the demo needs." }],
                    "model": "claude-code",
                }),
            )
            .await;
        assert_eq!(outcome["outcome"], "proposed", "{mode:?}: {outcome}");
        assert!(outcome["approved"].is_null(), "{mode:?}: {outcome}");
        assert_eq!(h.get("/v1/status").await["proposals"][&id], 1, "{mode:?}");
    }
}

#[tokio::test]
async fn approve_everything_approves_what_an_agent_proposes() {
    let h = Harness::new();
    cw_core::proposal_review::save_in(h.data.path(), cw_core::proposal_review::Mode::ApproveAll)
        .unwrap();
    let (id, _) = h.register(h.repo.path()).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    // The owner edits the note: what an agent sends now is a proposal.
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    let edited = note["text"].as_str().unwrap().to_string() + "\n## Gotchas\n\n- Mine.\n";
    h.put(
        &format!("/v1/repos/{id}/note?path={MATH_NOTE}"),
        json!({ "text": edited }),
    )
    .await;
    let brief = h
        .get(&format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"))
        .await;
    let outcome = h
        .put(
            &format!("/v1/repos/{id}/explanation?path={MATH_NOTE}"),
            json!({
                "base": brief["base"],
                "sections": [{ "heading": "What it does", "text": "It holds the arithmetic the demo needs." }],
                "model": "claude-code",
            }),
        )
        .await;
    assert_eq!(outcome["outcome"], "proposed", "{outcome}");
    // It says the proposal was applied at once, not that it waits.
    assert_eq!(outcome["approved"], true, "{outcome}");
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
    let after = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    let text = after["text"].as_str().unwrap();
    assert!(
        text.contains("It holds the arithmetic") && text.contains("Mine."),
        "{text}"
    );
}
