use super::*;

#[test]
fn a_logged_route_has_no_query() {
    assert_eq!(
        route("/v1/repos/r/search?q=secret&limit=5"),
        "/v1/repos/r/search"
    );
    assert_eq!(route("/v1/repos"), "/v1/repos");
    assert_eq!(route("/v1/x?"), "/v1/x");
    assert_eq!(route("?q=secret"), "");
    assert_eq!(route("/v1/x?a=1?b=2"), "/v1/x");
}

#[test]
fn a_missing_backend_program_is_told_in_plain_words() {
    let binary = Path::new("C:/Program Files/CodeLore/codelore.exe");
    let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "program not found");
    assert_eq!(
        start_failure(binary, &missing),
        "CodeLore's backend program (codelore.exe) is missing. Reinstall CodeLore."
    );

    // Any other cause keeps a short message and says what the system said.
    let denied = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
    let told = start_failure(binary, &denied);
    assert!(
        told.contains("codelore.exe") && told.contains("access denied"),
        "{told}"
    );
    assert!(!told.contains("Program Files"), "{told}");
}

#[test]
fn a_backend_that_does_not_answer_is_told_in_plain_words() {
    use std::io::{Error, ErrorKind};
    let plain =
        "CodeLore's backend is not answering. The app is reconnecting; try again in a moment.";
    for kind in [
        ErrorKind::ConnectionRefused,
        ErrorKind::ConnectionReset,
        ErrorKind::ConnectionAborted,
        ErrorKind::TimedOut,
        ErrorKind::BrokenPipe,
    ] {
        let told = request_failure(&ureq::Error::Io(Error::new(kind, "os error 10061")));
        assert_eq!(told, plain);
    }
    assert_eq!(
        request_failure(&ureq::Error::Timeout(ureq::Timeout::Global)),
        plain
    );

    // Any other cause keeps the error text.
    let other = request_failure(&ureq::Error::Io(Error::new(
        ErrorKind::PermissionDenied,
        "access denied",
    )));
    assert!(other.starts_with("backend request failed:"), "{other}");
    assert!(other.contains("access denied"), "{other}");
}

#[test]
fn encodes_query_values() {
    assert_eq!(encode("src/math.rs"), "src%2Fmath.rs");
    assert_eq!(encode("a b&c=d"), "a%20b%26c%3Dd");
    assert_eq!(encode("Ünï"), "%C3%9Cn%C3%AF");
    assert_eq!(encode("safe-_.~09azAZ"), "safe-_.~09azAZ");
}

#[test]
fn batch_results_keep_their_order_and_reasons() {
    let answer = serde_json::json!({ "results": [
        { "id": "a", "ok": true, "note_path": "01/A.md" },
        { "id": "b", "ok": false, "error": "proposal b is not pending" },
    ] });
    let results = parse_decide_results(&answer).unwrap();
    assert_eq!(results.len(), 2);
    assert!(results[0].ok && results[0].note_path.as_deref() == Some("01/A.md"));
    assert!(!results[1].ok && results[1].error.is_some());
    assert!(parse_decide_results(&serde_json::json!({})).is_err());
}

/// A backend that answers every request with `status` and `body`.
fn answering_backend(status: &'static str, body: &'static str) -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut reader = BufReader::new(stream.unwrap());
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim_end().is_empty() {
                    break;
                }
                if let Some((name, value)) = line.trim_end().split_once(": ")
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.parse().unwrap();
                }
            }
            // Closing on a body nobody read resets the connection.
            reader.read_exact(&mut vec![0; length]).unwrap();
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });
    url
}

#[test]
fn a_backend_without_the_decide_route_says_so_by_its_status() {
    let ids = ["a".to_string(), "b".to_string()];
    // An older backend's router: no such route, or the route of one
    // proposal taking the path and refusing the method.
    for status in ["404 Not Found", "405 Method Not Allowed"] {
        let backend = Backend::new(answering_backend(status, ""), "s".into(), Origin::Local);
        assert_eq!(
            backend.decide_proposals("r", true, &ids).unwrap_err(),
            "this backend cannot decide several proposals at once; update it",
            "{status}"
        );
    }
    // A backend that has the route keeps its own reason.
    let url = answering_backend("404 Not Found", r#"{"error":"no repository 404"}"#);
    let backend = Backend::new(url, "s".into(), Origin::Local);
    assert_eq!(
        backend.decide_proposals("r", true, &ids).unwrap_err(),
        "no repository 404"
    );
}

#[test]
fn get_optional_takes_a_404_as_nothing_there() {
    let missing = answering_backend(
        "404 Not Found",
        r#"{"error":"not found: no coverage report"}"#,
    );
    let backend = Backend::new(missing, "s".into(), Origin::Local);
    assert_eq!(backend.get_optional("/v1/repos/r/coverage"), Ok(None));

    let found = answering_backend("200 OK", r#"{"percent":50.0}"#);
    let backend = Backend::new(found, "s".into(), Origin::Local);
    assert_eq!(
        backend.get_optional("/v1/repos/r/coverage"),
        Ok(Some(serde_json::json!({"percent": 50.0})))
    );

    // Any other failure is still the backend's error.
    let failing = answering_backend("500 Internal Server Error", r#"{"error":"boom"}"#);
    let backend = Backend::new(failing, "s".into(), Origin::Local);
    assert_eq!(
        backend.get_optional("/v1/repos/r/coverage"),
        Err("boom".to_string())
    );
}

#[test]
fn a_backend_without_the_review_route_says_so_by_its_status() {
    for status in ["404 Not Found", "405 Method Not Allowed"] {
        let backend = Backend::new(answering_backend(status, ""), "s".into(), Origin::Local);
        assert_eq!(
            backend
                .review_proposal("r", "p", "hold", "me", Some("why"))
                .unwrap_err(),
            "this backend cannot take a reviewer's decision; update it",
            "{status}"
        );
    }
    // A backend that has the route keeps its own reason, and a hold it
    // took comes back as the proposal.
    let url = answering_backend("404 Not Found", r#"{"error":"no proposal p"}"#);
    let backend = Backend::new(url, "s".into(), Origin::Local);
    assert_eq!(
        backend
            .review_proposal("r", "p", "hold", "me", Some("why"))
            .unwrap_err(),
        "no proposal p"
    );
    let url = answering_backend("200 OK", r#"{"id":"p","status":"pending"}"#);
    let backend = Backend::new(url, "s".into(), Origin::Local);
    let held = backend
        .review_proposal("r", "p", "hold", "me", Some("why"))
        .unwrap();
    assert_eq!(held["id"], "p");
}

#[test]
fn only_an_older_backend_is_replaced() {
    assert!(is_older("0.1.0", "0.2.0"));
    assert!(is_older("0.2.0-rc.1", "0.2.0"));
    assert!(!is_older("0.2.0", "0.2.0"));
    // A newer backend was started by a newer client: keep it.
    assert!(!is_older("0.3.0", "0.2.0"));
    // A backend that does not say its version is kept.
    assert!(!is_older("", "0.2.0"));
}

/// A backend that answers `/v1/health` until it is asked to stop.
fn stoppable_backend(token: &'static str) -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.unwrap();
            let mut reader = BufReader::new(stream);
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let mut authorized = false;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim_end().is_empty() {
                    break;
                }
                authorized |= line.trim_end() == format!("Authorization: Bearer {token}")
                    || line.trim_end() == format!("authorization: Bearer {token}");
            }
            let shutdown = request_line.starts_with("POST /v1/shutdown ");
            let stop = shutdown && authorized;
            let (status, body) = if stop {
                ("202 Accepted", r#"{"status":"stopping"}"#)
            } else if shutdown {
                (
                    "401 Unauthorized",
                    r#"{"error":"missing or invalid bearer token"}"#,
                )
            } else {
                ("200 OK", r#"{"status":"ok","version":"0.0.1"}"#)
            };
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            stream.flush().unwrap();
            if stop {
                // Dropping the listener refuses every later connection.
                return;
            }
        }
    });
    url
}

/// A backend that answers each request with the headers it was sent, as
/// a JSON object with lower-case names. `/v1/status` is unknown to it, as
/// to a backend from before that route.
fn echoing_backend() -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let stream = stream.unwrap();
            let mut reader = BufReader::new(stream);
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let mut headers = serde_json::Map::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let Some((name, value)) = line.trim_end().split_once(": ") else {
                    break;
                };
                headers.insert(name.to_ascii_lowercase(), value.into());
            }
            // Closing on a body nobody read resets the connection, and
            // the client then never sees the answer.
            let length = headers
                .get("content-length")
                .and_then(Value::as_str)
                .and_then(|length| length.parse().ok())
                .unwrap_or(0);
            reader.read_exact(&mut vec![0; length]).unwrap();
            let (status, body) = if request_line.starts_with("GET /v1/status ") {
                ("404 Not Found", String::new())
            } else {
                ("200 OK", Value::Object(headers).to_string())
            };
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });
    url
}

#[test]
fn only_a_client_that_names_itself_sends_the_client_header() {
    let url = echoing_backend();
    let app = Backend::new(url.clone(), "secret".into(), Origin::Local);
    let sent = app.get("/v1/repos").unwrap();
    assert_eq!(sent["authorization"], "Bearer secret");
    assert_eq!(sent[cw_core::CLIENT_HEADER], Value::Null);

    let bridge = Backend::new(url, "secret".into(), Origin::Local).with_client(MCP_CLIENT);
    for sent in [
        bridge.get("/v1/repos").unwrap(),
        bridge.post("/v1/repos", &serde_json::json!({})).unwrap(),
        bridge
            .put("/v1/repos/a/note", &serde_json::json!({}))
            .unwrap(),
        bridge.delete("/v1/repos/a").unwrap(),
    ] {
        assert_eq!(sent["authorization"], "Bearer secret");
        assert_eq!(sent[cw_core::CLIENT_HEADER], "mcp");
    }
}

#[test]
fn a_backend_without_the_status_route_has_no_status() {
    let backend = Backend::new(echoing_backend(), "secret".into(), Origin::Local);
    assert_eq!(backend.status(), Ok(None));
    // A backend that is gone is an error, not "no status".
    let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", gone.local_addr().unwrap());
    drop(gone);
    assert!(
        Backend::new(url, "secret".into(), Origin::Local)
            .status()
            .is_err()
    );
}

#[test]
fn stop_asks_with_the_token_and_waits_until_the_backend_is_gone() {
    let url = stoppable_backend("secret");
    assert_eq!(health_version(&url).as_deref(), Some("0.0.1"));
    let wrong = Backend::new(url.clone(), "wrong".into(), Origin::Local);
    assert!(!wrong.stop());
    assert!(wrong.answers());
    let backend = Backend::new(url, "secret".into(), Origin::Local);
    assert!(backend.stop());
    assert!(!backend.answers());
}

/// The app asks its backend to stop as it quits, and GPUI waits only
/// 200 ms for that. On Windows a refused connection takes about two
/// seconds unless the connect is bounded.
#[test]
fn asking_a_dead_backend_to_stop_fails_at_once() {
    let backend = Backend::new(dead_address(), "secret".into(), Origin::Local);
    let asked = Instant::now();
    assert!(backend.shutdown().is_err());
    assert!(
        asked.elapsed() < Duration::from_millis(500),
        "took {:?}",
        asked.elapsed()
    );
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "codelore-client-{name}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn no_env(_: &str) -> Option<String> {
    None
}

/// An address nothing listens on.
fn dead_address() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}

#[test]
fn the_environment_names_the_backend_first() {
    let dir = temp_dir("env");
    // Nothing names a backend: the one on this machine is used.
    assert!(Backend::named(&dir, no_env).is_none());

    let env = |name: &str| match name {
        "CODELORE_URL" => Some("http://docker:7411/".to_string()),
        "CODELORE_TOKEN" => Some("from-env".to_string()),
        _ => None,
    };
    let backend = Backend::named(&dir, env).unwrap().unwrap();
    assert_eq!(backend.url(), "http://docker:7411");
    assert_eq!(backend.origin(), Origin::Env);
    assert!(backend.is_remote());

    // An address without its token is an error, not a fall back.
    let env = |name: &str| (name == "CODELORE_URL").then(|| "http://docker:7411".to_string());
    let error = Backend::named(&dir, env).unwrap().unwrap_err();
    assert!(error.contains("CODELORE_TOKEN"), "{error}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_legacy_variables_name_the_backend_and_the_new_ones_win() {
    let dir = temp_dir("legacy-env");
    let old = |name: &str| match name {
        "CODEWIKI_URL" => Some("http://old:7411".to_string()),
        "CODEWIKI_TOKEN" => Some("old-token".to_string()),
        _ => None,
    };
    let backend = Backend::named(&dir, old).unwrap().unwrap();
    assert_eq!(backend.url(), "http://old:7411");
    assert_eq!(backend.origin(), Origin::Env);

    let both = |name: &str| match name {
        "CODELORE_URL" => Some("http://new:7411".to_string()),
        "CODEWIKI_URL" => Some("http://old:7411".to_string()),
        "CODELORE_TOKEN" => Some(String::new()),
        "CODEWIKI_TOKEN" => Some("old-token".to_string()),
        _ => None,
    };
    let backend = Backend::named(&dir, both).unwrap().unwrap();
    assert_eq!(backend.url(), "http://new:7411");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_loopback_address_is_told_from_another_machine_by_its_text() {
    for url in [
        "http://127.0.0.1:7411",
        "http://127.0.0.1:7411/",
        "https://127.8.9.10",
        "http://localhost:7411/v1",
        "http://LOCALHOST",
        "http://[::1]:7411",
        "http://user:pw@127.0.0.1:1",
        " http://127.0.0.1:7411?x=1 ",
        "127.0.0.1:7411",
    ] {
        assert!(is_loopback_url(url), "{url}");
    }
    for url in [
        "http://docker:7411",
        "http://192.168.1.4:7411",
        "http://[fe80::1]:7411",
        "http://localhost.example.com",
        "http://127.0.0.1.example.com",
        "http://evil@nas:7411/127.0.0.1",
        "",
        "http://",
    ] {
        assert!(!is_loopback_url(url), "{url}");
    }
}

#[cfg(windows)]
#[test]
fn a_saved_backend_is_used_and_never_replaced_by_a_local_one() {
    // Made up: not a real token.
    const TOKEN: &str = "sample-token-for-tests-0042";
    let dir = temp_dir("saved");
    let url = stoppable_backend(TOKEN);
    remote::save_in(&dir, &url, Some(TOKEN)).unwrap();

    let backend = Backend::named(&dir, no_env).unwrap().unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(backend.origin(), Origin::Saved);
    assert!(backend.is_remote());

    // The environment still wins over it.
    let env = |name: &str| match name {
        "CODELORE_URL" => Some("http://docker:7411".to_string()),
        "CODELORE_TOKEN" => Some("from-env".to_string()),
        _ => None,
    };
    assert_eq!(
        Backend::named(&dir, env).unwrap().unwrap().origin(),
        Origin::Env
    );

    // It stops answering: that is an error. `connect` returns it and
    // starts nothing on this machine.
    assert!(backend.stop());
    let error = Backend::named(&dir, no_env).unwrap().unwrap_err();
    assert!(
        error.contains(&url) && error.contains("does not answer"),
        "{error}"
    );

    // Only the user's choice brings the local backend back.
    remote::set_in_use_in(&dir, false).unwrap();
    assert!(Backend::named(&dir, no_env).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_check_finds_a_dead_address_and_a_wrong_token() {
    let dir = temp_dir("check");
    let error = check_remote_in(&dir, "nas:7411", Some("t")).unwrap_err();
    assert!(error.contains("http://"), "{error}");
    // No token given and none saved.
    assert!(check_remote_in(&dir, "http://nas:7411", None).is_err());

    let dead = dead_address();
    let error = check_remote_in(&dir, &dead, Some("t")).unwrap_err();
    assert!(error.contains("no CodeLore backend answers"), "{error}");

    let url = guarded_backend("right");
    let error = check_remote_in(&dir, &url, Some("wrong")).unwrap_err();
    assert!(error.contains("did not accept the token"), "{error}");
    assert_eq!(
        check_remote_in(&dir, &format!("{url}/"), Some("right")).as_deref(),
        Ok("0.0.1")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn find_uses_a_running_backend_and_starts_none() {
    let dir = temp_dir("find");
    // Nothing is named and nothing runs: not found, and nothing started.
    assert!(matches!(Backend::find_in(&dir, no_env), Ok(None)));
    assert!(starts().last.is_none());
    assert!(std::fs::read_dir(&dir).unwrap().next().is_none());

    // `backend.json` names a backend that answers: that one, with its
    // token.
    let url = guarded_backend("right");
    let file = serde_json::json!({ "url": url, "token": "right" });
    std::fs::write(dir.join(BACKEND_FILE), file.to_string()).unwrap();
    let found = Backend::find_in(&dir, no_env).unwrap().unwrap();
    assert_eq!(found.url(), url);
    assert_eq!(found.origin(), Origin::Local);
    assert_eq!(found.get("/v1/repos"), Ok(serde_json::json!([])));

    // A named backend wins, as in `connect`.
    let env = |name: &str| match name {
        "CODELORE_URL" => Some("http://docker:7411".to_string()),
        "CODELORE_TOKEN" => Some("from-env".to_string()),
        _ => None,
    };
    let named = Backend::find_in(&dir, env).unwrap().unwrap();
    assert_eq!(named.origin(), Origin::Env);

    // The file names a backend that is gone: not found, and the file is
    // left for whoever starts the next one.
    let file = serde_json::json!({ "url": dead_address(), "token": "t" });
    std::fs::write(dir.join(BACKEND_FILE), file.to_string()).unwrap();
    assert!(matches!(Backend::find_in(&dir, no_env), Ok(None)));
    assert!(dir.join(BACKEND_FILE).exists());
    assert!(starts().last.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A program that runs for about `seconds` and does nothing else: the
/// stand-in for a backend's process.
#[cfg(windows)]
fn stand_in(seconds: u32) -> Child {
    Command::new("ping")
        .args(["-n", &(seconds + 1).to_string(), "127.0.0.1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// The starts of a process whose last backend is `child`, not yet named
/// in `backend.json`.
#[cfg(windows)]
fn started_last(child: Child) -> Mutex<Starts> {
    Mutex::new(Starts {
        last: Some(Started::new(child)),
        ..Starts::default()
    })
}

/// `backend.json` in `dir`, naming `url` and, when given, the process
/// that listens there.
#[cfg(windows)]
fn publish(dir: &Path, url: &str, pid: Option<u32>) {
    let file = serde_json::json!({ "url": url, "token": "t", "pid": pid });
    std::fs::write(dir.join(BACKEND_FILE), file.to_string()).unwrap();
}

#[cfg(windows)]
fn end(starts: Mutex<Starts>) {
    let starts = starts.into_inner().unwrap_or_else(PoisonError::into_inner);
    if let Some(mut last) = starts.last {
        let _ = last.child.kill();
        let _ = last.child.wait();
    }
}

#[cfg(windows)]
#[test]
fn a_start_waits_for_the_backend_this_program_is_starting() {
    let dir = temp_dir("starting");
    let child = stand_in(30);
    let pid = child.id();
    let starts = started_last(child);
    // It writes its file a moment later, once it listens.
    let url = guarded_backend("t");
    let writer = {
        let (dir, url) = (dir.clone(), url.clone());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            publish(&dir, &url, Some(pid));
        })
    };
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("a second backend was started".to_string())
    };
    let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
    writer.join().unwrap();
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 0);
    // It listened: from now on, a silence of it means it is ending.
    assert!(lock(&starts).last.as_ref().unwrap().published);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_backend_still_starting_holds_up_a_start_however_long_it_takes() {
    let dir = temp_dir("slow");
    // A cold disk or a virus scan keeps it from listening past the first
    // wait, and the user presses "Try again": no second one. The guard
    // keeps no age, so how long it has run does not matter.
    let starts = started_last(stand_in(30));
    let mut spawns = 0;
    for _ in 0..2 {
        let spawn = || {
            spawns += 1;
            Err("a second backend was started".to_string())
        };
        let error = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(1)).unwrap_err();
        assert!(error.contains("did not start within"), "{error}");
    }
    assert_eq!(spawns, 0);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_backend_that_ends_unanswered_while_waited_for_is_replaced_once() {
    let dir = temp_dir("ending");
    let starts = started_last(stand_in(30));
    // A stale file of another backend, which does not answer.
    publish(&dir, &dead_address(), None);
    let url = guarded_backend("t");
    let ended = std::sync::atomic::AtomicBool::new(false);
    let mut spawns = 0;
    std::thread::scope(|scope| {
        // It ends without answering while the start waits for it.
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(500));
            let mut starts = lock(&starts);
            let last = starts.last.as_mut().unwrap();
            last.child.kill().unwrap();
            last.child.wait().unwrap();
            ended.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        let spawn = || {
            spawns += 1;
            // Only once the one waited for ended: the start did wait.
            assert!(ended.load(std::sync::atomic::Ordering::SeqCst));
            assert!(!dir.join(BACKEND_FILE).exists(), "the stale file stayed");
            publish(&dir, &url, None);
            Ok(stand_in(30))
        };
        let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
        assert_eq!(backend.url(), url);
    });
    assert_eq!(spawns, 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn two_starts_waiting_for_a_backend_that_ends_replace_it_once() {
    let dir = temp_dir("two");
    let starts = started_last(stand_in(30));
    let url = guarded_backend("t");
    let spawns = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let start = || {
            let spawn = || {
                spawns.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                // A slow start, as of a program being scanned.
                std::thread::sleep(Duration::from_millis(300));
                publish(&dir, &url, None);
                Ok(stand_in(30))
            };
            Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10))
        };
        let first = scope.spawn(start);
        let second = scope.spawn(start);
        std::thread::sleep(Duration::from_millis(500));
        {
            let mut starts = lock(&starts);
            let last = starts.last.as_mut().unwrap();
            last.child.kill().unwrap();
            last.child.wait().unwrap();
        }
        assert_eq!(first.join().unwrap().unwrap().url(), url);
        assert_eq!(second.join().unwrap().unwrap().url(), url);
    });
    assert_eq!(spawns.load(std::sync::atomic::Ordering::SeqCst), 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn a_backend_that_listened_and_is_silent_now_holds_up_no_start() {
    let dir = temp_dir("published");
    // It listened and published, and now drains after a shutdown: its
    // file is still there, its port no longer answers.
    let child = stand_in(30);
    publish(&dir, &dead_address(), Some(child.id()));
    let starts = started_last(child);
    let url = guarded_backend("t");
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        publish(&dir, &url, None);
        Ok(stand_in(30))
    };
    let asked = Instant::now();
    let backend = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(10)).unwrap();
    assert!(asked.elapsed() < Duration::from_secs(3), "it waited");
    assert_eq!(backend.url(), url);
    assert_eq!(spawns, 1);
    end(starts);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_backend_is_started_while_starts_are_held() {
    let dir = temp_dir("held");
    let starts = Mutex::new(Starts {
        held: true,
        ..Starts::default()
    });
    let mut spawns = 0;
    let spawn = || {
        spawns += 1;
        Err("started".to_string())
    };
    let error = Backend::start_in(&dir, &starts, spawn, Duration::from_secs(2)).unwrap_err();
    assert!(error.contains("being updated"), "{error}");
    assert_eq!(spawns, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A backend that answers `/v1/health` to anyone and everything else
/// only to the holder of `token`.
fn guarded_backend(token: &'static str) -> String {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let mut reader = BufReader::new(stream);
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let mut authorized = false;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let line = line.trim_end();
                if line.is_empty() {
                    break;
                }
                authorized |= line.eq_ignore_ascii_case(&format!("authorization: Bearer {token}"));
            }
            let (status, body) = if request_line.starts_with("GET /v1/health ") {
                ("200 OK", r#"{"status":"ok","version":"0.0.1"}"#)
            } else if authorized {
                ("200 OK", "[]")
            } else {
                (
                    "401 Unauthorized",
                    r#"{"error":"missing or invalid bearer token"}"#,
                )
            };
            let mut stream = reader.into_inner();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            stream.flush().unwrap();
        }
    });
    url
}
