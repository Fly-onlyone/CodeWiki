use super::*;

/// `X-Hub-Signature-256` value for `body` under `secret`.
fn signature(secret: &str, body: &str) -> String {
    let mac = cw_core::hash::hmac_sha256(secret.as_bytes(), body.as_bytes());
    let hex: String = mac.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256={hex}")
}

#[tokio::test]
async fn git_webhook_is_off_without_a_secret() {
    let h = Harness::with_webhook_secret(None);
    let body = json!({ "repository": { "name": "demo" } }).to_string();
    let (status, _) = h
        .hook(&[("x-hub-signature-256", &signature(SECRET, &body))], &body)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn git_webhook_updates_the_matching_repository() {
    let h = Harness::new();
    let (id, name) = h.register(h.repo.path()).await;
    let body = json!({
        "ref": "refs/heads/main",
        "repository": { "name": name, "full_name": format!("acme/{name}") },
    })
    .to_string();
    let signed = signature(SECRET, &body);

    // The bearer token is not what opens this route.
    let bearer = format!("Bearer {TOKEN}");
    for headers in [
        vec![],
        vec![("authorization", bearer.as_str())],
        vec![("x-hub-signature-256", "sha256=00")],
        vec![("x-hub-signature-256", signed.trim_start_matches("sha256="))],
        vec![("x-gitlab-token", "wrong")],
    ] {
        let (status, _) = h.hook(&headers, &body).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{headers:?}");
    }
    // A signature covers the exact bytes sent.
    let (status, _) = h
        .hook(&[("x-hub-signature-256", &signed)], &format!("{body} "))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let other = json!({ "repository": { "name": "someone-elses-repo" } }).to_string();
    let (status, _) = h
        .hook(
            &[("x-hub-signature-256", &signature(SECRET, &other))],
            &other,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = h
        .hook(&[("x-hub-signature-256", &signature(SECRET, "{"))], "{")
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(h.get(&format!("/v1/repos/{id}/status")).await["notes"], 0);

    let (status, reply) = h.hook(&[("x-hub-signature-256", &signed)], &body).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{reply}");
    assert_eq!(reply["repo"], id);
    // The update runs after the response; it is the one `/update` runs.
    assert!(h.wait_for_notes(&id).await >= 4);
    assert!(h.repo.path().join("obsidian/_HOME.md").exists());
    // The status names the update while it runs and drops it when it ends.
    // The notes are written a moment before that, so wait for it.
    let mut running = h.get("/v1/status").await["updates"].clone();
    for _ in 0..600 {
        if running == json!([]) {
            break;
        }
        assert_eq!(running[0]["repo"], id);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        running = h.get("/v1/status").await["updates"].clone();
    }
    assert_eq!(running, json!([]), "the update never left the status");

    // GitLab sends the secret itself and names the project differently.
    let gitlab = json!({
        "object_kind": "push",
        "project": { "name": "Demo", "path_with_namespace": format!("group/sub/{name}") },
    })
    .to_string();
    let (status, reply) = h.hook(&[("x-gitlab-token", SECRET)], &gitlab).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{reply}");
    assert_eq!(reply["repo"], id);
}
