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
