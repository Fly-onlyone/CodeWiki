use super::*;

#[tokio::test]
async fn settings_need_the_token_and_start_at_the_defaults() {
    let h = Harness::new();
    let (status, _) = h.call("GET", "/v1/settings", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = h
        .call("PUT", "/v1/settings", Some("wrong"), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let settings = h.get("/v1/settings").await;
    assert_eq!(settings["writable"], true);
    assert_eq!(
        settings["secrets"],
        if cfg!(windows) { "dpapi" } else { "env_only" }
    );
    assert_eq!(
        settings["embed"]["model"],
        json!({ "value": null, "source": "default", "env": "CODELORE_EMBED_MODEL", "default": null })
    );
    // CodeLore calls no AI model: the settings of the writer it once had
    // are no settings.
    for retired in ["llm", "anthropic", "cliproxy"] {
        assert_eq!(settings.get(retired), None, "{retired}");
    }
    assert_eq!(settings["embed"]["problem"], Value::Null);
    assert_eq!(settings["embed"]["provider"]["value"], "local");
    assert_eq!(
        settings["embed"]["provider"]["options"],
        json!([
            "local",
            "lmstudio",
            "ollama",
            "llamacpp",
            "lemonade",
            "mistralrs",
            "openai",
            "none"
        ])
    );
    assert!(
        settings["embed"]["name"]
            .as_str()
            .unwrap()
            .starts_with("local")
    );
    assert_eq!(
        settings["openai"]["api_key"],
        json!({ "state": "unset", "hint": "", "env": "OPENAI_API_KEY" })
    );
    assert_eq!(
        settings["openai"]["base_url"]["value"],
        "https://api.openai.com/v1"
    );
    assert_eq!(settings["ollama"]["host"]["source"], "default");
    // Reading saves nothing.
    assert!(!h.data.path().join("settings.json").exists());
}

#[tokio::test]
async fn a_saved_setting_is_reported_and_takes_effect() {
    let h = Harness::new();
    let closed = closed_port();
    let settings = h
        .put(
            "/v1/settings",
            json!({
                "embed": { "provider": "Ollama", "model": " nomic " },
                "ollama": { "host": format!("{closed}/") },
            }),
        )
        .await;
    assert_eq!(settings["embed"]["provider"]["value"], "ollama");
    assert_eq!(settings["embed"]["provider"]["source"], "saved");
    assert_eq!(settings["embed"]["model"]["value"], "nomic");
    assert_eq!(settings["ollama"]["host"]["value"], closed);
    assert_eq!(settings["embed"]["name"], "ollama:nomic");
    assert_eq!(settings["embed"]["problem"], Value::Null);
    assert_eq!(h.get("/v1/settings").await, settings);

    // A field that is not named stays; `null` clears one.
    let settings = h
        .put("/v1/settings", json!({ "embed": { "model": null } }))
        .await;
    assert_eq!(settings["embed"]["provider"]["value"], "ollama");
    assert_eq!(settings["embed"]["model"]["value"], Value::Null);
    assert_eq!(settings["embed"]["model"]["source"], "default");
    // The embedder then takes its own default model.
    assert_eq!(settings["embed"]["name"], "ollama:embeddinggemma+gemma");

    // Blank text clears as well.
    let settings = h
        .put("/v1/settings", json!({ "embed": { "provider": "  " } }))
        .await;
    assert_eq!(settings["embed"]["provider"]["value"], "local");
    assert_eq!(settings["embed"]["provider"]["source"], "default");
    assert_eq!(settings["embed"]["problem"], Value::Null);
}

#[cfg(windows)]
#[tokio::test]
async fn a_saved_key_is_never_shown() {
    // Made up: not a real key.
    const KEY: &str = "sample-key-for-tests-0042";
    let h = Harness::new();
    let settings = h
        .put(
            "/v1/settings",
            json!({
                "embed": { "provider": "openai" },
                "openai": { "api_key": { "set": KEY }, "base_url": closed_port() },
            }),
        )
        .await;
    assert_eq!(
        settings["openai"]["api_key"],
        json!({ "state": "saved", "hint": "0042", "env": "OPENAI_API_KEY" })
    );
    assert!(
        settings["embed"]["name"]
            .as_str()
            .unwrap()
            .starts_with("openai:")
    );
    assert!(!settings.to_string().contains(KEY));
    assert!(!h.get("/v1/settings").await.to_string().contains(KEY));
    let file = fs::read_to_string(h.data.path().join("settings.json")).unwrap();
    assert!(!file.contains(KEY));

    let settings = h
        .put(
            "/v1/settings",
            json!({ "openai": { "api_key": { "remove": true } } }),
        )
        .await;
    assert_eq!(settings["openai"]["api_key"]["state"], "unset");
    let problem = settings["embed"]["problem"].as_str().unwrap();
    assert!(problem.contains("OPENAI_API_KEY"), "{problem}");
    h.put("/v1/settings", json!({ "embed": { "provider": null } }))
        .await;
}

#[tokio::test]
async fn a_change_that_cannot_be_applied_changes_nothing() {
    let h = Harness::new();
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": "ollama" }, "ollama": { "host": closed_port() } }),
    )
    .await;
    for (body, expected) in [
        (
            json!({ "embed": { "provider": "bert" } }),
            "unknown embedder 'bert'",
        ),
        (
            json!({ "embed": { "colour": "red" } }),
            "unknown setting 'embed.colour'",
        ),
        (
            json!({ "paint": { "colour": "red" } }),
            "unknown setting 'paint.colour'",
        ),
        // The writer CodeLore once had is no setting any more.
        (
            json!({ "llm": { "provider": "ollama" } }),
            "unknown setting 'llm.provider'",
        ),
        (
            json!({ "embed": { "model": 7 } }),
            "embed.model must be text or null",
        ),
        (json!({ "embed": "ollama" }), "'embed' must be an object"),
        (json!(["embed"]), "must be a JSON object"),
        (
            json!({ "openai": { "base_url": "api.openai.com" } }),
            "starts with http://",
        ),
        (
            json!({ "openai": { "api_key": "in the clear" } }),
            "openai.api_key takes",
        ),
        // One field that can be applied beside one that cannot.
        (
            json!({ "embed": { "model": "nomic", "provider": "bert" } }),
            "unknown embedder 'bert'",
        ),
    ] {
        let (status, error) = h.refused(body.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert!(error.contains(expected), "{body}: {error}");
    }
    let settings = h.get("/v1/settings").await;
    assert_eq!(settings["embed"]["provider"]["value"], "ollama");
    assert_eq!(settings["embed"]["model"]["value"], Value::Null);
    h.put("/v1/settings", json!({ "embed": { "provider": null } }))
        .await;
}

/// An environment in which only the embedder's model is set.
fn model_from_env(name: &str) -> Option<String> {
    (name == "CODELORE_EMBED_MODEL").then(|| "env-model".to_string())
}

fn builtin_from_env(name: &str) -> Option<String> {
    (name == "CODELORE_EMBED").then(|| "builtin".to_string())
}

/// The same, under the name the variable had before CodeLore was renamed.
fn legacy_model_from_env(name: &str) -> Option<String> {
    (name == "CODEWIKI_EMBED_MODEL").then(|| "old-env-model".to_string())
}

#[tokio::test]
async fn a_setting_given_by_its_legacy_variable_counts_as_given_by_the_environment() {
    let h = Harness::with_config(Some(SECRET), true, legacy_model_from_env);
    let settings = h.get("/v1/settings").await;
    assert_eq!(settings["embed"]["model"]["value"], "old-env-model");
    assert_eq!(settings["embed"]["model"]["source"], "env");
    // The page names the variable that set it, under the name it was set by.
    assert_eq!(settings["embed"]["model"]["env"], "CODEWIKI_EMBED_MODEL");
    // A setting no variable sets keeps its own name.
    assert_eq!(settings["embed"]["provider"]["env"], "CODELORE_EMBED");
    let (status, error) = h.refused(json!({ "embed": { "model": "other" } })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error.contains("set by the environment variable CODEWIKI_EMBED_MODEL"),
        "{error}"
    );
}

#[tokio::test]
async fn a_built_in_embedder_named_by_the_environment_says_it_was_removed() {
    let h = Harness::with_config(Some(SECRET), true, builtin_from_env);
    let settings = h.get("/v1/settings").await;
    let problem = settings["embed"]["problem"].as_str().unwrap_or_default();
    assert!(problem.contains("was removed"), "{problem}");
}

#[tokio::test]
async fn a_setting_given_by_the_environment_cannot_be_changed() {
    let h = Harness::with_config(Some(SECRET), true, model_from_env);
    let settings = h.get("/v1/settings").await;
    assert_eq!(
        settings["embed"]["model"],
        json!({ "value": "env-model", "source": "env", "env": "CODELORE_EMBED_MODEL", "default": null })
    );
    let (status, error) = h.refused(json!({ "embed": { "model": "other" } })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        error.contains("embed.model is set by the environment variable CODELORE_EMBED_MODEL"),
        "{error}"
    );
    // The settings beside it can still be changed, and work with it.
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "ollama" }, "ollama": { "host": closed_port() } }),
        )
        .await;
    assert_eq!(settings["embed"]["name"], "ollama:env-model");
    h.put("/v1/settings", json!({ "embed": { "provider": null } }))
        .await;
}

#[tokio::test]
async fn a_server_that_listens_beyond_this_machine_takes_no_changes() {
    let h = Harness::with_config(Some(SECRET), false, no_env);
    assert_eq!(h.get("/v1/settings").await["writable"], false);
    let (status, error) = h
        .refused(json!({ "embed": { "provider": "ollama" } }))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(error.contains("environment variables"), "{error}");
    assert!(!h.data.path().join("settings.json").exists());
}

/// Answer one HTTP request with `status` and `reply`, in place of an
/// embedder's server. Returns the address to point a setting at.
fn stand_in(status: u16, reply: Value) -> String {
    use std::io::{BufRead, BufReader, Read, Write};

    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((key, value)) = line.split_once(':')
                && key.eq_ignore_ascii_case("content-length")
            {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let text = reply.to_string();
        let mut stream = reader.into_inner();
        write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        )
        .unwrap();
        stream.flush().unwrap();
    });
    url
}

#[tokio::test]
async fn a_test_reports_whether_the_embedder_answers() {
    let h = Harness::new();
    let (status, _) = h.call("POST", "/v1/settings/test/embed", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // The embedder that needs no server.
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], true, "{result}");
    assert!(result["name"].as_str().unwrap().starts_with("local"));
    assert!(result["dimensions"].as_u64().unwrap() > 0);
    assert!(result["ms"].is_u64(), "{result}");

    let server = stand_in(200, json!({ "embeddings": [[0.1, 0.2, 0.3]] }));
    h.put(
        "/v1/settings",
        json!({
            "embed": { "provider": "ollama", "model": "nomic" },
            "ollama": { "host": server },
        }),
    )
    .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], true, "{result}");
    assert_eq!(result["name"], "ollama:nomic");
    assert_eq!(result["dimensions"], 3);

    // The server says no: its own explanation comes back. That is an
    // answer, not an error of this backend.
    let server = stand_in(404, json!({ "error": "model \"nomic\" not found" }));
    h.put("/v1/settings", json!({ "ollama": { "host": server } }))
        .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], false, "{result}");
    assert_eq!(result["name"], "ollama:nomic");
    let error = result["error"].as_str().unwrap();
    assert!(
        error.contains("404") && error.contains("not found"),
        "{error}"
    );

    // Settings that select nothing usable say what is missing.
    h.put("/v1/settings", json!({ "embed": { "provider": "openai" } }))
        .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], false);
    assert_eq!(result["name"], Value::Null);
    assert!(
        result["error"].as_str().unwrap().contains("OPENAI_API_KEY"),
        "{result}"
    );

    // Semantic search turned off is said too.
    h.put("/v1/settings", json!({ "embed": { "provider": "none" } }))
        .await;
    let result = h.post("/v1/settings/test/embed", None).await;
    assert_eq!(result["ok"], false);
    assert_eq!(result["error"], "semantic search is turned off");
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": null, "model": null }, "ollama": { "host": null } }),
    )
    .await;
}

#[tokio::test]
async fn the_routes_of_the_built_in_writer_are_gone() {
    let h = Harness::new();
    for (method, uri) in [("POST", "/v1/settings/test/llm"), ("GET", "/v1/cliproxy")] {
        let (status, _) = h.call(method, uri, Some(TOKEN), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {uri}");
    }
}

#[tokio::test]
async fn the_local_servers_are_offered_with_their_addresses() {
    let h = Harness::new();
    let settings = h.get("/v1/settings").await;
    let options: Vec<&str> = settings["embed"]["provider"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o.as_str().unwrap())
        .collect();
    let wanted = [
        "local",
        "lmstudio",
        "ollama",
        "llamacpp",
        "lemonade",
        "mistralrs",
        "openai",
        "none",
    ];
    assert_eq!(options, wanted);
    assert_eq!(
        settings["lmstudio"]["url"]["default"],
        "http://127.0.0.1:1234"
    );
    assert_eq!(settings["lmstudio"]["api_key"]["state"], "unset");
    assert_eq!(
        settings["llamacpp"]["url"]["default"],
        "http://127.0.0.1:9931"
    );
    assert_eq!(
        settings["lemonade"]["url"]["default"],
        "http://127.0.0.1:13305"
    );
    assert_eq!(
        settings["mistralrs"]["url"]["default"],
        "http://127.0.0.1:1234"
    );
}

#[tokio::test]
async fn an_address_must_be_http() {
    let h = Harness::new();
    let (status, error) = h.refused(json!({ "lmstudio": { "url": "ftp://x" } })).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(error.contains("lmstudio.url"), "{error}");
    let settings = h
        .put(
            "/v1/settings",
            json!({ "lmstudio": { "url": "http://h:1/" } }),
        )
        .await;
    assert_eq!(settings["lmstudio"]["url"]["value"], "http://h:1");
}

#[tokio::test]
async fn a_change_of_embedder_clears_the_model_unless_it_names_one() {
    let h = Harness::new();
    h.put(
        "/v1/settings",
        json!({
            "embed": { "provider": "ollama", "model": "m" },
            "ollama": { "host": closed_port() },
            "lmstudio": { "url": closed_port() },
        }),
    )
    .await;
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio" } }),
        )
        .await;
    assert_eq!(settings["embed"]["model"]["value"], Value::Null);
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio", "model": "x" } }),
        )
        .await;
    assert_eq!(settings["embed"]["model"]["value"], "x");
    // A model the environment gives is left alone.
    let h = Harness::with_config(Some(SECRET), true, model_from_env);
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": closed_port() } }),
        )
        .await;
    assert_eq!(settings["embed"]["model"]["value"], "env-model");
}

#[tokio::test]
async fn a_local_server_without_a_model_says_to_choose_one() {
    let h = Harness::new();
    let settings = h
        .put(
            "/v1/settings",
            json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": closed_port() } }),
        )
        .await;
    let problem = settings["embed"]["problem"].as_str().unwrap();
    assert!(problem.contains("choose a model"), "{problem}");
}

#[tokio::test]
async fn the_model_list_comes_from_the_chosen_server() {
    let h = Harness::new();
    let (status, _) = h.call("GET", "/v1/settings/embed/models", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let server = stand_in(
        200,
        json!({ "data": [
            { "id": "nomic-embed-text-v1.5", "type": "embeddings", "state": "loaded" },
            { "id": "qwen3-8b", "type": "llm", "state": "not-loaded" }
        ] }),
    );
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": server } }),
    )
    .await;
    let list = h.get("/v1/settings/embed/models").await;
    assert_eq!(list["provider"], "lmstudio");
    assert_eq!(list["reachable"], true, "{list}");
    assert_eq!(list["problem"], Value::Null);
    let models = list["models"].as_array().unwrap();
    assert_eq!(models.iter().filter(|m| m["embedding"] == true).count(), 1);
    assert_eq!(
        models[0],
        json!({ "id": "nomic-embed-text-v1.5", "embedding": true, "loaded": true })
    );
}

#[tokio::test]
async fn the_model_list_says_when_the_server_does_not_answer() {
    let h = Harness::new();
    let closed = closed_port();
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": "lmstudio" }, "lmstudio": { "url": closed } }),
    )
    .await;
    let list = h.get("/v1/settings/embed/models").await;
    assert_eq!(list["reachable"], false, "{list}");
    assert_eq!(list["models"], Value::Null);
    let problem = list["problem"].as_str().unwrap();
    assert!(problem.contains("LM Studio"), "{problem}");
}

#[tokio::test]
async fn the_model_list_says_plainly_that_a_refusing_server_does_not_answer() {
    let h = Harness::new();
    let closed = closed_port();
    h.put(
        "/v1/settings",
        json!({ "embed": { "provider": "llamacpp" }, "llamacpp": { "url": closed } }),
    )
    .await;
    let list = h.get("/v1/settings/embed/models").await;
    assert_eq!(list["reachable"], false, "{list}");
    assert_eq!(
        list["problem"],
        format!("llama.cpp does not answer at {closed}."),
        "{list}"
    );
}

#[tokio::test]
async fn local_lists_no_models() {
    let h = Harness::new();
    let list = h.get("/v1/settings/embed/models").await;
    assert_eq!(list["provider"], "local");
    assert_eq!(list["reachable"], true);
    assert_eq!(list["models"], Value::Null);
    assert_eq!(list["problem"], Value::Null);
}
