use super::*;

const FAST: Duration = Duration::from_millis(5);

#[test]
fn failures_stand_out_and_routine_requests_stay_quiet() {
    assert_eq!(
        request_level(
            "/v1/repos/a1/update",
            StatusCode::INTERNAL_SERVER_ERROR,
            FAST
        ),
        log::Level::Warn
    );
    assert_eq!(
        request_level("/v1/repos", StatusCode::UNAUTHORIZED, FAST),
        log::Level::Info
    );
    assert_eq!(
        request_level("/v1/repos/a1/update", StatusCode::OK, SLOW_REQUEST),
        log::Level::Info
    );
    assert_eq!(
        request_level("/v1/repos/a1/notes", StatusCode::OK, FAST),
        log::Level::Debug
    );
    // Clients poll the health check; even a slow one is routine.
    assert_eq!(
        request_level("/v1/health", StatusCode::OK, SLOW_REQUEST),
        log::Level::Debug
    );
    assert_eq!(
        request_level("/v1/health", StatusCode::SERVICE_UNAVAILABLE, FAST),
        log::Level::Warn
    );
}

#[test]
fn a_request_is_traced_by_its_route_and_polls_are_not() {
    assert_eq!(
        trace_name("GET", Some("/v1/repos/{id}/search")).as_deref(),
        Some("GET /v1/repos/{id}/search")
    );
    assert_eq!(trace_name("GET", Some("/v1/status")), None);
    assert_eq!(trace_name("GET", Some("/v1/health")), None);
    // A request no route matched.
    assert_eq!(trace_name("GET", None), None);
}

/// The trace layer sits on the outer router, which has the token-guarded
/// routes nested under `/v1`: it must see their whole route, not the
/// nest's.
#[tokio::test]
async fn the_outer_layer_sees_the_route_of_a_nested_request() {
    use std::sync::{Arc, Mutex};
    use tower::ServiceExt as _;

    let seen = Arc::new(Mutex::new(None::<String>));
    let record = {
        let seen = seen.clone();
        move |request: Request, next: Next| {
            let seen = seen.clone();
            async move {
                *seen.lock().unwrap() = request
                    .extensions()
                    .get::<MatchedPath>()
                    .map(|path| path.as_str().to_string());
                next.run(request).await
            }
        }
    };
    let inner = Router::new().route("/repos/{id}/notes", get(|| async { "ok" }));
    let app = Router::new()
        .route("/v1/health", get(|| async { "ok" }))
        .nest("/v1", inner)
        .layer(middleware::from_fn(record));

    let request = axum::http::Request::get("/v1/repos/a1/notes?name=secret")
        .body(axum::body::Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        seen.lock().unwrap().as_deref(),
        Some("/v1/repos/{id}/notes")
    );
}

mod flood {
    //! Many agents at once (issue 36): a client that only reads does not wait
    //! for the writers, and a call that cannot run is told so.

    use super::*;
    use crate::{ServerConfig, gate::NoteGate, state};
    use axum::body::{Body, to_bytes};
    use tower::ServiceExt as _;

    /// Longer than any of these answers takes, far below the time a writer
    /// would hold the lock for.
    const SOON: Duration = Duration::from_secs(10);

    struct Fixture {
        state: AppState,
        repo: tempfile::TempDir,
        data: tempfile::TempDir,
    }

    /// A backend with one registered repository, whose note calls wait for
    /// `patience`.
    fn fixture(patience: Duration) -> (Fixture, String) {
        let (data, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(repo.path().join("lib.py"), "def run():\n    return 1\n").unwrap();
        let mut state = state(ServerConfig {
            data_dir: data.path().to_path_buf(),
            token: "t".into(),
            webhook_secret: None,
            settings_writable: true,
            env: |_| None,
            host: crate::Host {
                embedder: || None,
                configure_embedder: |_| {},
            },
        });
        std::sync::Arc::get_mut(&mut state.0).unwrap().notes = NoteGate::with_patience(patience);
        let id = crate::repos::add(data.path(), &repo.path().to_string_lossy())
            .unwrap()
            .id;
        let fixture = Fixture { state, repo, data };
        (fixture, id)
    }

    impl Fixture {
        async fn call(&self, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
            let request = axum::http::Request::builder()
                .method(method)
                .uri(uri)
                .header("authorization", "Bearer t")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap();
            let answer = routes(self.state.clone()).oneshot(request);
            let response = tokio::time::timeout(SOON, answer)
                .await
                .expect("the call waited for the writer")
                .unwrap();
            let status = response.status();
            let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
            (status, serde_json::from_slice(&bytes).unwrap())
        }
    }

    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "another writer that holds the lock is what the test is about"
    )]
    async fn a_listed_project_is_found_while_a_writer_holds_the_lock() {
        let (f, id) = fixture(SOON);
        let path = f.repo.path().to_string_lossy().to_string();
        let _writer = f.state.0.write_lock.lock().unwrap();
        let (status, entry) = f.call("POST", "/v1/repos", json!({ "path": path })).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(entry["id"], json!(id));
    }

    /// The bridge of another machine names a folder this one does not have.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "another writer that holds the lock is what the test is about"
    )]
    async fn a_folder_of_another_machine_is_refused_while_a_writer_holds_the_lock() {
        let (f, _) = fixture(SOON);
        let path = f.repo.path().join("not-here").to_string_lossy().to_string();
        let _writer = f.state.0.write_lock.lock().unwrap();
        let (status, body) = f.call("POST", "/v1/repos", json!({ "path": path })).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert!(
            body["error"]
                .as_str()
                .unwrap()
                .ends_with("is not an existing folder"),
            "{body}"
        );
    }

    /// A worktree whose folder went is left out of the list at once, and
    /// forgotten once nobody holds the lock.
    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "another writer that holds the lock is what the test is about"
    )]
    async fn the_list_of_projects_does_not_wait_to_forget_a_worktree() {
        let (f, id) = fixture(SOON);
        let mut entries = crate::repos::load(f.data.path()).unwrap();
        let mut gone = entries[0].clone();
        gone.id = "gone".into();
        gone.path = f.repo.path().join("gone").to_string_lossy().to_string();
        gone.worktree_of = Some(id.clone());
        entries.push(gone);
        let file = f.data.path().join("repos.json");
        std::fs::write(&file, serde_json::to_string(&entries).unwrap()).unwrap();

        let writer = f.state.0.write_lock.lock().unwrap();
        let (status, listed) = f.call("GET", "/v1/repos", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed.as_array().unwrap().len(), 1);
        assert_eq!(listed[0]["id"], json!(id));
        assert_eq!(crate::repos::load(f.data.path()).unwrap().len(), 2);
        drop(writer);

        f.call("GET", "/v1/repos", Value::Null).await;
        assert_eq!(crate::repos::load(f.data.path()).unwrap().len(), 1);
    }

    #[tokio::test]
    #[expect(
        clippy::await_holding_lock,
        reason = "another writer that holds the lock is what the test is about"
    )]
    async fn a_submission_that_cannot_run_is_answered_as_busy() {
        let (f, id) = fixture(Duration::from_millis(50));
        let _writer = f.state.0.write_lock.lock().unwrap();
        let uri = format!("/v1/repos/{id}/explanation?path=x.md");
        let (status, body) = f.call("PUT", &uri, json!({ "base": "" })).await;
        assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
        let error = body["error"].as_str().unwrap();
        assert!(error.starts_with("CodeLore is busy"), "{error}");
        assert!(error.contains("nothing was changed"), "{error}");
        // The status answers, and nothing waits any more.
        let (status, body) = f.call("GET", "/v1/status", Value::Null).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["note_calls"], json!({ "waiting": 0 }));
    }

    /// Two syncs that waited for the same lock are one sync; one asked for
    /// afterwards runs.
    #[tokio::test(flavor = "multi_thread")]
    async fn syncs_that_wait_together_run_once() {
        let (f, id) = fixture(SOON);
        let began = |f: &Fixture| f.state.0.synced.lock().unwrap().get(&id).unwrap().0;
        let writer = f.state.0.write_lock.lock().unwrap();
        let ask = || {
            let (state, id) = (f.state.clone(), id.clone());
            std::thread::spawn(move || {
                super::super::repos::run_update(&state, &id).map(|report| report.notes_total)
            })
        };
        let (one, two) = (ask(), ask());
        // Both are counted as running before they wait for the lock.
        while f.state.0.activity.report()["updates"]
            .as_array()
            .is_none_or(|updates| updates.len() < 2)
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(writer);
        let totals = (one.join().unwrap().unwrap(), two.join().unwrap().unwrap());
        assert_eq!(totals.0, totals.1);
        let updates = || f.state.0.updates.load(std::sync::atomic::Ordering::Relaxed);
        assert_eq!(updates(), 1);
        let first = began(&f);
        ask().join().unwrap().unwrap();
        assert_eq!(updates(), 2);
        assert!(began(&f) > first);
    }
}
