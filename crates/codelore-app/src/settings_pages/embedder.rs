//! The Search category's embedder: the servers, their models and what
//! each needs to run.

use super::*;

pub(super) fn embedder_name(provider: &str) -> &str {
    match provider {
        "local" => "Word forms: no model needed",
        "lmstudio" => "LM Studio",
        "ollama" => "Ollama",
        "llamacpp" => "Llama / llama.cpp",
        "lemonade" => "Lemonade",
        "mistralrs" => "mistral.rs",
        "openai" => "OpenAI-compatible",
        "none" => "Off: full-text search only",
        other => other,
    }
}

/// What the settings of `section` select, or why they select nothing usable.
pub(super) fn in_use(settings: &Value, section: &str, nothing: &str) -> Block {
    let chosen = &settings[section];
    match (chosen["problem"].as_str(), chosen["name"].as_str()) {
        (Some(problem), _) => Block::Alert {
            tone: Tone::Warning,
            text: problem.to_string(),
            button: None,
        },
        (None, Some(name)) => Block::Text(vec![text("In use: "), code(name), text(".")]),
        (None, None) => Block::Text(vec![text(nothing)]),
    }
}

/// The line a test left, when one ran.
pub(super) fn tested(test: &Tested) -> Option<Block> {
    let (tone, text) = match test {
        Tested::Not => return None,
        Tested::Running => (Tone::Info, "Testing…".to_string()),
        Tested::Done { ok: true, text } => (Tone::Success, text.clone()),
        Tested::Done { ok: false, text } => (Tone::Error, text.clone()),
    };
    Some(Block::Alert {
        tone,
        text,
        button: None,
    })
}

pub(super) fn search(model: &Model) -> Vec<Block> {
    let Some(settings) = model.settings else {
        return without_settings(model);
    };
    let chooser = provider(
        model,
        settings,
        "embed",
        "Embedder",
        "Finds notes and symbols by meaning",
        embedder_name,
    );
    let provider_id = settings["embed"]["provider"]["value"]
        .as_str()
        .unwrap_or("");
    let mut embedder = vec![chooser];
    embedder.extend(server_rows(model, settings, provider_id));
    embedder.extend([
        in_use(settings, "embed", "Semantic search is off."),
        Block::Text(vec![text(
            "A new embedder serves the next search. The stored vectors are rebuilt at the next Sync; until then search is full-text alone.",
        )]),
        Block::Buttons(vec![
            Press::new("Test", Action::TestEmbedder).disabled(*model.embed_test == Tested::Running),
            Press::new("Sync now", Action::Sync),
        ]),
    ]);
    embedder.extend(tested(model.embed_test));
    let in_use = settings["embed"]["name"].as_str();
    embedder.extend(
        model
            .job
            .filter(|j| job_runs(j) || belongs_to(j, in_use))
            .into_iter()
            .flat_map(job),
    );
    let mut blocks: Vec<Block> = remote_notice(model).into_iter().collect();
    blocks.push(card("Embedder", embedder));
    blocks
}

/// The address and key rows of a server, then its model, then how to start
/// it. Nothing for the word-form embedder and for none.
pub(super) fn server_rows(model: &Model, settings: &Value, provider: &str) -> Vec<Block> {
    let address = |id: FieldId, label: &str, help: &str| field(model, settings, id, label, help);
    let key = |id: FieldId, label: &str| {
        secret(
            model,
            settings,
            id,
            label,
            "Only if the server asks for one",
        )
    };
    let mut rows = match provider {
        "lmstudio" => vec![
            address(FieldId::LmStudioUrl, "LM Studio address", ""),
            key(FieldId::LmStudioKey, "LM Studio key"),
        ],
        "ollama" => vec![address(FieldId::OllamaHost, "Ollama address", "")],
        "llamacpp" => vec![
            address(FieldId::LlamaCppUrl, "Llama address", ""),
            key(FieldId::LlamaCppKey, "Llama key"),
        ],
        "lemonade" => vec![
            address(FieldId::LemonadeUrl, "Lemonade address", ""),
            key(FieldId::LemonadeKey, "Lemonade key"),
        ],
        "mistralrs" => vec![address(FieldId::MistralRsUrl, "mistral.rs address", "")],
        "openai" => vec![
            secret(
                model,
                settings,
                FieldId::OpenAiKey,
                "OpenAI API key",
                "For the OpenAI embedder",
            ),
            address(
                FieldId::OpenAiBaseUrl,
                "OpenAI address",
                "Any server that speaks the OpenAI protocol",
            ),
        ],
        _ => return Vec::new(),
    };
    let keyed = rows.iter().any(|row| matches!(row, Block::Secret { .. }));
    rows.extend(model_rows(model, settings));
    if let Some(help) = serve_help(provider) {
        rows.push(Block::Text(help));
    }
    if keyed {
        rows.push(Block::Text(vec![text(
            "A key is stored encrypted for your Windows user and is never shown again.",
        )]));
    }
    rows
}

/// The model of the chosen server: a choice from the list the server gave,
/// or a typed name when it gave none, and a button to ask again.
pub(super) fn model_rows(model: &Model, settings: &Value) -> Vec<Block> {
    let entry = &settings["embed"]["model"];
    let chosen = entry["value"].as_str().unwrap_or("");
    // A list of another server's models, read before the choice changed, is
    // not offered.
    let provider = settings["embed"]["provider"].get("value");
    let current = model
        .embed_models
        .filter(|models| provider.is_some_and(|chosen| models["provider"] == *chosen));
    let listed = current
        .and_then(|models| models["models"].as_array())
        .filter(|models| !models.is_empty());
    let mut rows = Vec::new();
    match listed {
        Some(models) => {
            rows.push(Block::Select {
                label: "Model".into(),
                help: Some("The models the server lists; embedding ones come first".into()),
                options: Some(chosen)
                    .filter(|chosen| {
                        !chosen.is_empty() && !models.iter().any(|listed| listed["id"] == *chosen)
                    })
                    .into_iter()
                    .chain(models.iter().filter_map(|listed| listed["id"].as_str()))
                    .map(|id| Choice {
                        label: id.to_string(),
                        action: Action::SetSetting {
                            section: "embed".into(),
                            field: "model".into(),
                            value: Some(id.into()),
                        },
                        selected: id == chosen,
                        icon: None,
                    })
                    .collect(),
                locked: lock(model, settings, entry),
                note: None,
                detail: None,
                // A choice is a request to the backend.
                typeahead: false,
            });
            // A server may not serve a model it does not list. llama.cpp and
            // mistral.rs would embed with the one they hold, under the name
            // of the one chosen.
            let provider = provider.and_then(Value::as_str).unwrap_or("");
            if !chosen.is_empty() && !lists(models, provider, chosen) {
                rows.push(Block::Alert {
                    tone: Tone::Warning,
                    text: format!(
                        "{} does not list {chosen}; choose a model it serves.",
                        server_label(provider)
                    ),
                    button: None,
                });
            }
        }
        None => {
            rows.push(field(
                model,
                settings,
                FieldId::EmbedModel,
                "Model",
                "The name the server knows the model by",
            ));
            let problem = current
                .filter(|models| models["reachable"] == false)
                .and_then(|models| models["problem"].as_str());
            rows.extend(problem.map(|problem| Block::Alert {
                tone: Tone::Warning,
                // The page asks again by itself; the Refresh button below
                // asks at once.
                text: format!(
                    "{}. CodeLore tries again on its own.",
                    problem.trim_end_matches('.')
                ),
                button: None,
            }));
        }
    }
    rows.push(Block::Buttons(vec![Press::new(
        "Refresh",
        Action::RefreshEmbedModels,
    )]));
    rows
}

/// Whether the models a server listed hold `chosen`. Ollama takes a name
/// without a tag as its `latest`: "The tag is optional and, if not provided,
/// will default to latest" (https://github.com/ollama/ollama/blob/main/docs/api.md).
pub(super) fn lists(models: &[Value], provider: &str, chosen: &str) -> bool {
    let latest = format!("{chosen}:latest");
    models.iter().any(|listed| {
        listed["id"] == chosen || (provider == "ollama" && listed["id"] == latest.as_str())
    })
}

/// How a message names the server of `provider`, as the backend's messages
/// do. Only the address and key rows say "Llama", after Llama for Windows.
pub(crate) fn server_label(provider: &str) -> &str {
    match provider {
        "lmstudio" => "LM Studio",
        "ollama" => "Ollama",
        "llamacpp" => "llama.cpp",
        "lemonade" => "Lemonade",
        "mistralrs" => "mistral.rs",
        "openai" => "OpenAI",
        other => other,
    }
}

/// How to get an embedding model going in the server, one line.
// Commands checked against each server's docs:
// Ollama: https://ollama.com/library/embeddinggemma (`ollama pull embeddinggemma`).
// mistral.rs: https://docs.mistralrs.dev/reference/supported-models/ lists
// Qwen/Qwen3-Embedding-0.6B as an embedding model, and `mistralrs serve -m <model>`
// is the serve form of its README, on port 1234. `--host 127.0.0.1` keeps it off
// the network: the default 0.0.0.0 exposes a server without authentication and
// brings up a Windows Firewall prompt
// (https://github.com/ericlbuehler/mistral.rs/blob/master/docs/src/content/docs/guides/serve/openai-compatible-apis.md).
// Lemonade: nomic-embed-text-v1-GGUF is in
// https://github.com/lemonade-sdk/lemonade/blob/main/src/cpp/resources/server_models.json
// llama-server: `-ub` is the physical batch (512 by default) and `-b` the
// logical one; a bidirectional encoder's whole input must fit the physical
// batch (https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md).
pub(super) fn serve_help(provider: &str) -> Option<Vec<Span>> {
    Some(match provider {
        "lmstudio" => vec![text(
            "In LM Studio, download an embedding model and start the server on the Developer tab. LM Studio and mistral.rs both use port 1234.",
        )],
        "ollama" => vec![
            text("Run "),
            code("ollama pull embeddinggemma"),
            text(", or name another embedding model."),
        ],
        "llamacpp" => vec![
            text(
                "Load an embedding model (GGUF) in Llama for Windows, or start llama-server with one. Both use port 9931. For long texts, start llama-server with ",
            ),
            code("-ub 2048 -b 2048"),
            text(", or add those flags to the custom serve arguments of Llama for Windows."),
        ],
        "lemonade" => vec![text(
            "Pull an embedding model in Lemonade, such as nomic-embed-text-v1-GGUF.",
        )],
        "mistralrs" => vec![
            text("Run "),
            code("mistralrs serve --host 127.0.0.1 -m Qwen/Qwen3-Embedding-0.6B"),
            text(". mistral.rs and LM Studio both use port 1234."),
        ],
        _ => return None,
    })
}
