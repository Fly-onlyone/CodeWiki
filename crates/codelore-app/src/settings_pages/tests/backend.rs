//! The tests of what the settings show of the backend: its saved keys and
//! the variables that lock a field, a backend elsewhere, semantic search and
//! its embedders and jobs, and the Backend page.

use super::*;

#[test]
fn a_saved_key_shows_its_end_and_can_be_replaced_or_removed() {
    let mut fixture = Fixture::new();
    let mut settings = defaults();
    settings["openai"]["api_key"] =
        json!({ "state": "saved", "hint": "1234", "env": "OPENAI_API_KEY" });
    settings["embed"]["provider"]["value"] = json!("openai");
    fixture.settings = Some(settings);
    fixture.notes.insert(FieldId::OpenAiKey, Note::Saved);

    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(
        words.contains("OpenAI API key: Saved, ends in 1234 (saved)"),
        "{words}"
    );
    let actions = doc.actions();
    assert!(actions.contains(&Action::ReplaceSecret(FieldId::OpenAiKey)));
    assert!(actions.contains(&Action::RemoveSecret(FieldId::OpenAiKey)));
    // A saved key has no input until it is to be replaced.
    assert!(!doc.fields().contains(&FieldId::OpenAiKey));

    fixture.typing.insert(FieldId::OpenAiKey);
    let doc = fixture.page(Category::Search);
    assert!(doc.fields().contains(&FieldId::OpenAiKey));
    assert!(
        doc.actions()
            .contains(&Action::KeepSecret(FieldId::OpenAiKey))
    );

    // A key this user cannot decrypt says so.
    fixture.typing.clear();
    fixture.settings.as_mut().unwrap()["openai"]["api_key"]["state"] = json!("unreadable");
    let words = fixture.page(Category::Search).words();
    assert!(
        words.contains("OpenAI API key: Saved, but it cannot be read"),
        "{words}"
    );
}

#[test]
fn a_setting_from_the_environment_is_locked_and_says_which_variable() {
    let mut fixture = Fixture::new();
    let mut settings = defaults();
    settings["embed"]["provider"]["value"] = json!("openai");
    settings["embed"]["provider"]["source"] = json!("env");
    settings["embed"]["model"] = json!({
        "value": "text-embedding-3-small", "source": "env", "env": "CODELORE_EMBED_MODEL"
    });
    settings["openai"]["api_key"]["state"] = json!("env");
    settings["embed"]["name"] = json!(null);
    settings["embed"]["problem"] = json!("the openai embedder needs a key");
    fixture.settings = Some(settings);

    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(
        words.contains("[Set by CODELORE_EMBED in the backend's environment]"),
        "{words}"
    );
    assert!(
        words.contains("Model: <typed> [Set by CODELORE_EMBED_MODEL in the backend's environment]"),
        "{words}"
    );
    assert!(words.contains("[Set by OPENAI_API_KEY in the backend's environment]"));
    // The backend names the variable that set it: the legacy one, when only
    // that one is set.
    let mut legacy = Fixture::new();
    let mut settings = defaults();
    settings["embed"]["provider"]["value"] = json!("openai");
    settings["embed"]["model"] = json!({
        "value": "m", "source": "env", "env": "CODEWIKI_EMBED_MODEL"
    });
    legacy.settings = Some(settings);
    let legacy_words = legacy.page(Category::Search).words();
    assert!(
        legacy_words.contains("[Set by CODEWIKI_EMBED_MODEL in the backend's environment]"),
        "{legacy_words}"
    );
    assert!(words.contains("the openai embedder needs a key"));
    // A locked select offers no choice; what is not locked still does.
    let actions = doc.actions();
    assert!(!actions.iter().any(|a| matches!(
        a,
        Action::SetSetting { section, field, .. } if section == "embed" && field == "provider"
    )));
    assert!(actions.contains(&Action::TestEmbedder));
}

#[test]
fn a_backend_on_another_machine_shows_its_settings_and_takes_none() {
    let mut fixture = Fixture::new();
    fixture.origin = Some(Origin::Saved);
    fixture.url = Some("http://nas:7411".into());
    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(words.contains("runs on another machine"), "{words}");
    assert!(words.contains("[Set on the backend at http://nas:7411]"));
    assert!(
        !doc.actions()
            .iter()
            .any(|a| matches!(a, Action::SetSetting { .. } | Action::ReplaceSecret(_)))
    );
}

#[test]
fn a_backend_that_cannot_save_a_key_says_where_to_put_it() {
    let mut fixture = Fixture::new();
    let mut settings = defaults();
    settings["secrets"] = json!("env_only");
    settings["embed"]["provider"]["value"] = json!("openai");
    fixture.settings = Some(settings);
    let words = fixture.page(Category::Search).words();
    assert!(
        words.contains("This backend cannot save a key; set OPENAI_API_KEY in its environment"),
        "{words}"
    );
}

#[test]
fn a_page_that_needs_the_backend_says_so_while_it_waits_or_fails() {
    let mut fixture = Fixture::new();
    fixture.settings = None;
    assert!(
        fixture
            .page(Category::Search)
            .words()
            .contains("Reading the backend's settings")
    );
    fixture.error = Some("backend returned 404".into());
    let words = fixture.page(Category::Search).words();
    assert!(
        words.contains("could not be read: backend returned 404"),
        "{words}"
    );
    // The other categories do not depend on it.
    assert!(
        fixture
            .page(Category::Appearance)
            .words()
            .contains("Theme: Nord")
    );
}

#[test]
fn semantic_search_offers_the_embedders_a_test_and_a_sync() {
    let mut fixture = Fixture::new();
    fixture.embed_test = Tested::Done {
        ok: true,
        text: "Works: local-hash-v1:384, 384 dimensions, 2 ms".into(),
    };
    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(
        words.contains("Embedder: Word forms: no model needed ("),
        "{words}"
    );
    assert!(words.contains("In use: local-hash-v1:384."));
    assert!(words.contains("rebuilt at the next Sync"));
    assert!(words.contains("Works: local-hash-v1:384"));
    let actions = doc.actions();
    for name in [
        "local",
        "lmstudio",
        "ollama",
        "llamacpp",
        "lemonade",
        "mistralrs",
        "openai",
        "none",
    ] {
        assert!(actions.contains(&set("embed", name)), "{name}");
    }
    assert!(actions.contains(&Action::TestEmbedder));
    assert!(actions.contains(&Action::Sync));
    // The word-form embedder connects to nothing: no rows of a server.
    assert!(doc.fields().is_empty(), "{:?}", doc.fields());
    assert!(!words.contains("Refresh"), "{words}");

    // While a test runs, it cannot be started again.
    fixture.embed_test = Tested::Running;
    let doc = fixture.page(Category::Search);
    assert!(doc.words().contains("Testing…"));
    assert!(!doc.actions().contains(&Action::TestEmbedder));
}

/// The page with `provider` chosen.
fn search_with(provider: &str, models: Option<Value>) -> Doc {
    let mut fixture = Fixture::new();
    fixture.settings.as_mut().unwrap()["embed"]["provider"]["value"] = json!(provider);
    fixture.embed_models = models;
    fixture.page(Category::Search)
}

#[test]
fn each_server_shows_only_its_own_rows() {
    use FieldId::*;
    let rows = [
        ("lmstudio", vec![LmStudioUrl, LmStudioKey]),
        ("ollama", vec![OllamaHost]),
        ("llamacpp", vec![LlamaCppUrl, LlamaCppKey]),
        ("lemonade", vec![LemonadeUrl, LemonadeKey]),
        ("mistralrs", vec![MistralRsUrl]),
        ("openai", vec![OpenAiKey, OpenAiBaseUrl]),
    ];
    for (provider, mut expected) in rows {
        // No list is loaded, so the model is typed.
        expected.push(EmbedModel);
        let doc = search_with(provider, None);
        assert_eq!(doc.fields(), expected, "{provider}");
        assert!(
            doc.actions().contains(&Action::RefreshEmbedModels),
            "{provider}"
        );
    }
    for provider in ["local", "none"] {
        let doc = search_with(provider, None);
        assert!(doc.fields().is_empty(), "{provider}");
        assert!(
            !doc.actions().contains(&Action::RefreshEmbedModels),
            "{provider}"
        );
    }
    // How to start each server, and what keeps a key.
    // A long text needs a physical batch larger than llama-server's own.
    let llama = search_with("llamacpp", None).words();
    assert!(
        llama.contains("-ub 2048 -b 2048") && llama.contains("port 9931"),
        "{llama}"
    );
    let words = search_with("mistralrs", None).words();
    assert!(words.contains("mistralrs serve --host 127.0.0.1 -m Qwen/Qwen3-Embedding-0.6B"));
    // A command is set in the code font, not between backticks.
    for (provider, command) in [
        ("ollama", "ollama pull embeddinggemma"),
        (
            "mistralrs",
            "mistralrs serve --host 127.0.0.1 -m Qwen/Qwen3-Embedding-0.6B",
        ),
        ("llamacpp", "-ub 2048 -b 2048"),
    ] {
        let doc = search_with(provider, None);
        let spans: Vec<&Span> = doc
            .flat()
            .into_iter()
            .filter_map(|block| match block {
                Block::Text(line) => Some(line),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(spans.contains(&&code(command)), "{provider}: {spans:?}");
        assert!(!doc.words().contains('`'), "{provider}");
    }
    assert!(!words.contains("stored encrypted"), "{words}");
    assert!(
        search_with("lmstudio", None)
            .words()
            .contains("stored encrypted")
    );
}

#[test]
fn a_listed_server_offers_its_models_to_choose() {
    let mut fixture = Fixture::new();
    {
        let settings = fixture.settings.as_mut().unwrap();
        settings["embed"]["provider"]["value"] = json!("lmstudio");
        settings["embed"]["model"]["value"] = json!("a");
    }
    fixture.embed_models = Some(json!({
        "provider": "lmstudio", "reachable": true, "problem": null,
        "models": [{ "id": "a", "embedding": true }, { "id": "b", "embedding": null }],
    }));
    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(words.contains("Model: a (a / b)"), "{words}");
    let choose_b = Action::SetSetting {
        section: "embed".into(),
        field: "model".into(),
        value: Some("b".into()),
    };
    assert!(doc.actions().contains(&choose_b));
    assert!(!doc.fields().contains(&FieldId::EmbedModel));
    assert!(doc.actions().contains(&Action::RefreshEmbedModels));
}

#[test]
fn a_server_that_does_not_answer_keeps_the_typed_model_and_says_why() {
    let doc = search_with(
        "llamacpp",
        Some(json!({
            "provider": "llamacpp", "reachable": false, "models": null,
            "problem": "Llama is not running at http://127.0.0.1:9931",
        })),
    );
    let words = doc.words();
    assert!(
        words.contains("Llama is not running at http://127.0.0.1:9931"),
        "{words}"
    );
    assert!(
        words.contains("CodeLore tries again on its own."),
        "{words}"
    );
    assert!(doc.fields().contains(&FieldId::EmbedModel));
    assert!(doc.actions().contains(&Action::RefreshEmbedModels));
}

#[test]
fn a_model_that_is_not_listed_stays_chosen() {
    let mut fixture = Fixture::new();
    {
        let settings = fixture.settings.as_mut().unwrap();
        settings["embed"]["provider"]["value"] = json!("lmstudio");
        settings["embed"]["model"]["value"] = json!("zzz");
    }
    fixture.embed_models = Some(json!({
        "provider": "lmstudio", "reachable": true, "problem": null,
        "models": [{ "id": "a", "embedding": true }, { "id": "b", "embedding": null }],
    }));
    let words = fixture.page(Category::Search).words();
    assert!(words.contains("Model: zzz (zzz / a / b)"), "{words}");
    // Without a model, none is claimed.
    fixture.settings.as_mut().unwrap()["embed"]["model"]["value"] = json!(null);
    let words = fixture.page(Category::Search).words();
    assert!(words.contains("Model:  (a / b)"), "{words}");
}

#[test]
fn a_model_the_server_does_not_list_is_warned_about() {
    let mut fixture = Fixture::new();
    {
        let settings = fixture.settings.as_mut().unwrap();
        settings["embed"]["provider"]["value"] = json!("llamacpp");
        settings["embed"]["model"]["value"] = json!("zzz");
    }
    fixture.embed_models = Some(json!({
        "provider": "llamacpp", "reachable": true, "problem": null,
        "models": [{ "id": "a", "embedding": null }],
    }));
    let warning = "llama.cpp does not list zzz; choose a model it serves.";
    let words = fixture.page(Category::Search).words();
    assert!(words.contains(warning), "{words}");
    // The choice stays as it is.
    assert!(words.contains("Model: zzz (zzz / a)"), "{words}");

    // A listed model, or none, is not warned about.
    for chosen in [json!("a"), json!(null)] {
        fixture.settings.as_mut().unwrap()["embed"]["model"]["value"] = chosen;
        let words = fixture.page(Category::Search).words();
        assert!(!words.contains("does not list"), "{words}");
    }

    // Ollama takes a name without a tag as its latest.
    {
        let settings = fixture.settings.as_mut().unwrap();
        settings["embed"]["provider"]["value"] = json!("ollama");
        settings["embed"]["model"]["value"] = json!("embeddinggemma");
    }
    fixture.embed_models = Some(json!({
        "provider": "ollama", "reachable": true, "problem": null,
        "models": [{ "id": "embeddinggemma:latest", "embedding": true }],
    }));
    let words = fixture.page(Category::Search).words();
    assert!(!words.contains("does not list"), "{words}");
}

#[test]
fn the_models_of_another_server_are_not_offered() {
    let doc = search_with(
        "ollama",
        Some(json!({
            "provider": "lmstudio", "reachable": true, "problem": null,
            "models": [{ "id": "a", "embedding": true }],
        })),
    );
    assert!(doc.fields().contains(&FieldId::EmbedModel));
    assert!(doc.words().contains("Model: <typed>"), "{}", doc.words());
}

#[test]
fn a_model_set_by_the_environment_is_not_offered_for_choosing() {
    let mut fixture = Fixture::new();
    {
        let settings = fixture.settings.as_mut().unwrap();
        settings["embed"]["provider"]["value"] = json!("lmstudio");
        settings["embed"]["model"] = json!({
            "value": "a", "source": "env", "env": "CODELORE_EMBED_MODEL"
        });
    }
    fixture.embed_models = Some(json!({
        "provider": "lmstudio", "reachable": true, "problem": null,
        "models": [{ "id": "a", "embedding": true }, { "id": "b", "embedding": null }],
    }));
    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(
        words.contains(
            "Model: a (a / b) [Set by CODELORE_EMBED_MODEL in the backend's environment]"
        ),
        "{words}"
    );
    assert!(!doc.actions().iter().any(|a| matches!(
        a,
        Action::SetSetting { section, field, .. } if section == "embed" && field == "model"
    )));
}

/// The job as `GET /v1/embed/job` gives it.
fn embedding(done: u64) -> Value {
    json!({
        "phase": "embedding", "model": "m", "repo": "r", "repo_index": 1,
        "repo_count": 1, "docs_done": done, "docs_total": 20,
        "skipped": [], "note": null, "error": null,
    })
}

#[test]
fn a_running_job_shows_how_far_it_is_and_can_be_cancelled() {
    let mut fixture = Fixture::new();
    fixture.job = Some(json!({
        "phase": "embedding", "repo": "r", "docs_done": 5, "docs_total": 20,
    }));
    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(words.contains("Embedding r 25%: 5 of 20"), "{words}");
    assert!(doc.actions().contains(&Action::CancelEmbedJob));
    assert!(job_runs(&embedding(3)));
}

#[test]
fn a_failed_job_says_why() {
    let mut fixture = Fixture::new();
    fixture.job = Some(json!({
        "phase": "failed", "repo": "r",
        "error": "LM Studio is not running at http://127.0.0.1:1234",
    }));
    let doc = fixture.page(Category::Search);
    let words = doc.words();
    assert!(
        words.contains("LM Studio is not running at http://127.0.0.1:1234"),
        "{words}"
    );
    assert!(!doc.actions().contains(&Action::CancelEmbedJob));
    assert!(!job_runs(fixture.job.as_ref().unwrap()));
}

#[test]
fn the_last_job_of_another_embedder_is_left_out() {
    // Found in the clean-Windows test: llama.cpp's failed job still showed
    // under Ollama after the embedder was changed.
    let mut fixture = Fixture::new();
    fixture.job = Some(json!({
        "phase": "failed", "model": "llamacpp:vm-embed-missing", "repo": "r",
        "error": "llama.cpp does not list vm-embed-missing; choose a model it serves",
    }));
    let words = fixture.page(Category::Search).words();
    assert!(!words.contains("did not work"), "{words}");

    // The same failure of the embedder in use is shown.
    fixture.job.as_mut().unwrap()["model"] = json!("local-hash-v1:384");
    let words = fixture.page(Category::Search).words();
    assert!(words.contains("did not work"), "{words}");

    // A running job shows whichever embedder it is for: it can be cancelled.
    let mut running = embedding(4);
    running["model"] = json!("llamacpp:vm-embed-stub");
    fixture.job = Some(running);
    assert!(
        fixture
            .page(Category::Search)
            .actions()
            .contains(&Action::CancelEmbedJob)
    );
}

#[test]
fn a_job_that_is_over_leaves_its_word() {
    let mut fixture = Fixture::new();
    fixture.job = Some(json!({ "phase": "cancelled" }));
    let doc = fixture.page(Category::Search);
    assert!(doc.words().contains("Stopped."), "{}", doc.words());
    assert!(!doc.actions().contains(&Action::CancelEmbedJob));

    fixture.job = Some(json!({
        "phase": "done", "note": "Every repository was embedded.",
        "skipped": [{ "repo": "old", "error": "the index is damaged" }],
    }));
    let words = fixture.page(Category::Search).words();
    assert!(words.contains("Every repository was embedded."), "{words}");
    assert!(
        words.contains("Left out: old (the index is damaged)."),
        "{words}"
    );

    // A job that went well says nothing.
    fixture.job = Some(json!({ "phase": "done", "note": null, "skipped": [] }));
    assert!(!fixture.page(Category::Search).words().contains("Left out"));

    // No job at all shows nothing either.
    fixture.job = None;
    assert!(
        !fixture
            .page(Category::Search)
            .words()
            .contains("Embedding r")
    );
}

#[test]
fn the_search_page_offers_no_built_in_model() {
    let doc = Fixture::new().page(Category::Search);
    let words = doc.words();
    assert!(!words.contains("Built-in model"), "{words}");
    assert!(!words.contains("Install"), "{words}");
}

#[test]
fn the_backend_page_names_the_backend_and_offers_another() {
    let mut fixture = Fixture::new();
    let doc = fixture.page(Category::Backend);
    let words = doc.words();
    assert!(words.contains("Connected to http://127.0.0.1:7411."));
    assert!(words.contains("runs on this machine"));
    assert_eq!(doc.fields(), [FieldId::RemoteUrl, FieldId::RemoteToken]);
    // Nothing is saved: only Connect.
    assert_eq!(doc.actions(), [Action::ConnectRemote]);

    fixture.origin = Some(Origin::Saved);
    fixture.url = Some("http://nas:7411".into());
    fixture.saved = Some(cl_client::Remote {
        url: "http://nas:7411".into(),
        in_use: true,
        token_hint: "0042".into(),
    });
    fixture.connect = Some(Note::Saved);
    let doc = fixture.page(Category::Backend);
    let words = doc.words();
    assert!(words.contains("It is the backend saved below."));
    assert!(words.contains("One is saved, ending in 0042; leave empty to keep it"));
    assert!(words.contains("Connect | Use local backend | Forget"));
    assert!(words.contains("Connected."));
    assert!(doc.actions().contains(&Action::UseLocalBackend));
    assert!(doc.actions().contains(&Action::ForgetRemote));

    // A try that failed says why.
    fixture.connect = Some(Note::Error(
        "no CodeLore backend answers at http://nas:7411".into(),
    ));
    assert!(
        fixture
            .page(Category::Backend)
            .words()
            .contains("no CodeLore backend answers")
    );
}

#[test]
fn the_variable_wins_over_a_saved_backend_and_locks_the_fields() {
    let mut fixture = Fixture::new();
    fixture.origin = Some(Origin::Env);
    fixture.env_url = Some("http://docker:7411".into());
    fixture.url = fixture.env_url.clone();
    let doc = fixture.page(Category::Backend);
    let words = doc.words();
    assert!(words.contains("CODELORE_URL names it."));
    assert!(
        words
            .contains("Address: <typed> [CODELORE_URL is set and wins over an address saved here]")
    );
    assert!(!doc.actions().contains(&Action::ConnectRemote));
}
