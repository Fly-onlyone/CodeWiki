use super::*;

/// The one pending proposal of a repository.
async fn the_pending_proposal(h: &Harness, id: &str) -> String {
    let proposals = h.get(&format!("/v1/repos/{id}/proposals")).await;
    let pending: Vec<&Value> = proposals
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["status"] == "pending")
        .collect();
    assert_eq!(pending.len(), 1, "{proposals}");
    pending[0]["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_reviewer_holds_a_pending_proposal_and_it_stays_pending() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let uri = format!("/v1/repos/{id}/proposals/{pid}/review");

    // Every word is needed, and the reason is short.
    for body in [
        json!({ "decision": "hold", "by": "auto review (m)", "reason": "  " }),
        json!({ "decision": "hold", "by": "", "reason": "why" }),
        json!({ "decision": "hold", "by": "x".repeat(129), "reason": "why" }),
        json!({ "decision": "hold", "by": "auto review (m)", "reason": "x".repeat(501) }),
        json!({ "decision": "hold", "by": "auto review (m)" }),
        json!({ "decision": "reject", "by": "auto review (m)", "reason": "no" }),
        json!({ "by": "auto review (m)", "reason": "why" }),
    ] {
        let (status, answer) = h.call("POST", &uri, Some(TOKEN), Some(body.clone())).await;
        assert!(status.is_client_error(), "{body}: {status} {answer}");
    }
    let held = h.get(&format!("/v1/repos/{id}/proposals/{pid}")).await;
    assert!(held["proposal"]["held"].is_null(), "{held}");

    let held = h
        .post(
            &uri,
            Some(json!({
                "decision": "hold",
                "by": "auto review (m)",
                "reason": " drops a line the owner wrote ",
            })),
        )
        .await;
    assert_eq!(held["status"], "pending", "{held}");
    assert_eq!(held["held"]["by"], "auto review (m)");
    assert_eq!(held["held"]["reason"], "drops a line the owner wrote");
    assert!(held["held"]["at"].as_str().is_some_and(|at| !at.is_empty()));
    // The queue shows it, and the note is as the owner left it.
    let listed = h.get(&format!("/v1/repos/{id}/proposals")).await;
    assert_eq!(listed[0]["held"]["by"], "auto review (m)", "{listed}");
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    assert!(!note["text"].as_str().unwrap().contains("for the demo"));

    // A proposal that does not exist is not found; one that is decided
    // cannot be held.
    let (status, _) = h
        .call(
            "POST",
            &format!("/v1/repos/{id}/proposals/no-such-proposal/review"),
            Some(TOKEN),
            Some(json!({ "decision": "hold", "by": "me", "reason": "why" })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    h.post(&format!("/v1/repos/{id}/proposals/{pid}/reject"), None)
        .await;
    let (status, answer) = h
        .call(
            "POST",
            &uri,
            Some(TOKEN),
            Some(json!({ "decision": "hold", "by": "me", "reason": "why" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(answer["error"].as_str().unwrap().contains("not pending"));
}

#[tokio::test]
async fn a_reviewer_text_is_kept_on_one_line() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let held = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/review"),
            Some(json!({
                "decision": "hold",
                "by": "auto review (\nm\r\n)",
                "reason": "  first line\n\nsecond\tline  \r\nthird ",
            })),
        )
        .await;
    assert_eq!(held["held"]["by"], "auto review ( m )", "{held}");
    assert_eq!(held["held"]["reason"], "first line second line third");
    // Blanks collapse before the length check: 600 characters that are
    // mostly blanks still fit.
    let spaced = format!("a{}b", "\n".repeat(600));
    let held = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/review"),
            Some(json!({ "decision": "hold", "by": "m", "reason": spaced })),
        )
        .await;
    assert_eq!(held["held"]["reason"], "a b", "{held}");
}

#[tokio::test]
async fn a_reviewer_approval_records_who_decided() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let uri = format!("/v1/repos/{id}/proposals/{pid}/review");

    let (status, _) = h
        .call(
            "POST",
            &uri,
            Some(TOKEN),
            Some(json!({ "decision": "approve", "by": " " })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let approved = h
        .post(
            &uri,
            Some(json!({ "decision": "approve", "by": "auto review (m)" })),
        )
        .await;
    assert_eq!(approved["status"], "approved");
    assert_eq!(approved["decided_by"], "auto review (m)");
    let note = h
        .get(&format!("/v1/repos/{id}/note?path={MATH_NOTE}"))
        .await;
    assert!(note["text"].as_str().unwrap().contains("for the demo"));
    // The search sees what the approval wrote.
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 0);
}

#[tokio::test]
async fn a_reviewer_cannot_approve_a_retire_proposal_and_the_notes_stay() {
    let h = Harness::new();
    let root = h.repo.path();
    let vault = root.join("obsidian");
    write(root, "legacy/Quokka.cfg", "mode = old\nretries = 3\n");
    write(
        &vault,
        "06-Notes/Quokka Settings.md",
        "---\ntags: [notes]\n---\n\n# Quokka Settings\n\n> Mine.\n\n## Source\n\n- `legacy/Quokka.cfg`\n",
    );
    let (id, _) = h.register(root).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "code and wiki"]);
    fs::remove_dir_all(root.join("legacy")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "retire legacy"]);
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let uri = format!("/v1/repos/{id}/proposals/{pid}/review");

    let (status, answer) = h
        .call(
            "POST",
            &uri,
            Some(TOKEN),
            Some(json!({ "decision": "approve", "by": "auto review (m)" })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
    assert!(
        answer["error"]
            .as_str()
            .unwrap()
            .contains("deletes notes; hold it for a person"),
        "{answer}"
    );
    // Nothing changed: the note is there and the proposal waits.
    assert!(vault.join("06-Notes/Quokka Settings.md").exists());
    assert_eq!(h.get("/v1/status").await["proposals"][&id], 1);
    assert_eq!(the_pending_proposal(&h, &id).await, pid);

    // It may hold it, and a person may then approve it.
    let held = h
        .post(
            &uri,
            Some(
                json!({ "decision": "hold", "by": "auto review (m)", "reason": "deletes a note" }),
            ),
        )
        .await;
    assert_eq!(held["status"], "pending", "{held}");
    let done = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(done["status"], "approved", "{done}");
    assert!(!vault.join("06-Notes/Quokka Settings.md").exists());
}

#[tokio::test]
async fn the_hold_route_is_gone_and_a_person_s_approval_takes_no_by() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    h.post(&format!("/v1/repos/{id}/update"), None).await;
    let pid = the_pending_proposal(&h, &id).await;
    let (status, _) = h
        .call(
            "POST",
            &format!("/v1/repos/{id}/proposals/{pid}/hold"),
            Some(TOKEN),
            Some(json!({ "by": "me", "reason": "why" })),
        )
        .await;
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::METHOD_NOT_ALLOWED,
        "{status}"
    );
    // A `by` on the person's route is not read: nobody is named.
    let approved = h
        .post(
            &format!("/v1/repos/{id}/proposals/{pid}/approve"),
            Some(json!({ "by": "auto review (m)" })),
        )
        .await;
    assert_eq!(approved["status"], "approved");
    assert!(approved["decided_by"].is_null(), "{approved}");
}

#[tokio::test]
async fn an_approval_by_a_person_names_nobody() {
    let h = Harness::new();
    let id = repo_with_a_hand_edited_note(&h).await;
    let report = h.post(&format!("/v1/repos/{id}/update"), None).await;
    // Without approve everything the report lists what waits, as before.
    assert_eq!(report["proposed"], json!(["01-Core/demo/Math Module.md"]));
    assert_eq!(report["approved"], json!([]), "{report}");
    let pid = the_pending_proposal(&h, &id).await;
    let approved = h
        .post(&format!("/v1/repos/{id}/proposals/{pid}/approve"), None)
        .await;
    assert_eq!(approved["status"], "approved");
    assert!(approved["decided_by"].is_null(), "{approved}");
}
