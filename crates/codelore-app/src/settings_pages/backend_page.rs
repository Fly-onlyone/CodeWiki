//! The Backend category, and the embedding job the Search category shows.

use super::*;

/// Whether an embedding job is under way.
pub fn job_runs(job: &Value) -> bool {
    job["phase"] == "embedding"
}

/// Whether a job that is over was the embedder's in use. After a change of
/// embedder the last job is the old one's, and its word would be about a
/// server no longer chosen. A job that names no model is shown.
pub(super) fn belongs_to(job: &Value, in_use: Option<&str>) -> bool {
    match job["model"].as_str() {
        Some(model) => in_use == Some(model),
        None => true,
    }
}

/// What the embedding job that runs, or the last that ran, has to say.
pub(super) fn job(job: &Value) -> Vec<Block> {
    let count = |name: &str| job[name].as_u64().unwrap_or(0);
    let alert = |tone: Tone, text: String| Block::Alert {
        tone,
        text,
        button: None,
    };
    match job["phase"].as_str() {
        Some("embedding") => {
            let (done, total) = (count("docs_done"), count("docs_total"));
            vec![
                Block::Progress {
                    label: format!(
                        "Embedding {}",
                        job["repo"].as_str().unwrap_or("a repository")
                    ),
                    share: (total > 0).then_some(done as f32 / total as f32),
                    detail: format!("{done} of {total}"),
                    moving: true,
                },
                Block::Buttons(vec![Press::new("Cancel", Action::CancelEmbedJob)]),
            ]
        }
        Some("failed") => vec![alert(
            Tone::Error,
            format!(
                "The embedding did not work: {}",
                job["error"].as_str().unwrap_or("no reason was given")
            ),
        )],
        Some("cancelled") => vec![alert(
            Tone::Info,
            "Stopped. What was embedded is kept; the next Sync goes on from there.".into(),
        )],
        Some("done") => {
            let mut out = Vec::new();
            if let Some(note) = job["note"].as_str() {
                out.push(alert(Tone::Info, note.to_string()));
            }
            let skipped: Vec<String> = job["skipped"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|skipped| {
                    format!(
                        "{} ({})",
                        skipped["repo"].as_str().unwrap_or("a repository"),
                        skipped["error"].as_str().unwrap_or("no reason was given")
                    )
                })
                .collect();
            if !skipped.is_empty() {
                out.push(alert(
                    Tone::Warning,
                    format!("Left out: {}.", skipped.join("; ")),
                ));
            }
            out
        }
        _ => Vec::new(),
    }
}

pub(super) fn backend(model: &Model) -> Vec<Block> {
    let how = match model.origin {
        Some(Origin::Local) => "It runs on this machine and stops when CodeLore closes.",
        Some(Origin::Env) => "CODELORE_URL names it. It is left running when CodeLore closes.",
        Some(Origin::Saved) => {
            "It is the backend saved below. It is left running when CodeLore closes."
        }
        None => "",
    };
    let connection = match model.backend_url {
        Some(url) => vec![
            Block::Text(vec![text("Connected to "), code(url), text(".")]),
            Block::Text(vec![text(how)]),
        ],
        None => vec![Block::Text(vec![text("Not connected to a backend.")])],
    };

    // The variable wins, so the fields would change nothing.
    let locked = model
        .env_url
        .map(|_| "CODELORE_URL is set and wins over an address saved here".to_string());
    let saved = model.saved_remote;
    let token_help = match saved {
        Some(remote) if remote.token_hint.is_empty() => {
            "One is saved; leave empty to keep it".into()
        }
        Some(remote) => format!(
            "One is saved, ending in {}; leave empty to keep it",
            remote.token_hint
        ),
        None => "Stored encrypted for your Windows user".to_string(),
    };
    let mut other = vec![
        Block::Text(vec![text(
            "Use a backend in Docker or on another machine. The app and an agent's MCP bridge on this machine then read the same wikis.",
        )]),
        Block::Field {
            id: FieldId::RemoteUrl,
            label: "Address".into(),
            help: None,
            locked: locked.clone(),
            note: None,
        },
        Block::Field {
            id: FieldId::RemoteToken,
            label: "Token".into(),
            help: Some(token_help),
            locked: locked.clone(),
            note: None,
        },
    ];
    let working = model.connect == Some(&Note::Working);
    let mut buttons = vec![
        Press::new("Connect", Action::ConnectRemote)
            .primary()
            .disabled(locked.is_some() || working),
    ];
    if saved.is_some_and(|remote| remote.in_use) {
        buttons.push(Press::new("Use local backend", Action::UseLocalBackend).disabled(working));
    }
    if saved.is_some() {
        buttons.push(Press::new("Forget", Action::ForgetRemote).disabled(working));
    }
    other.push(Block::Buttons(buttons));
    other.extend(model.connect.map(|note| {
        let (tone, text) = match note {
            Note::Working => (Tone::Info, "Checking the backend…".to_string()),
            Note::Saved => (Tone::Success, "Connected.".to_string()),
            Note::Error(error) => (Tone::Error, error.clone()),
        };
        Block::Alert {
            tone,
            text,
            button: None,
        }
    }));
    vec![
        card("Connection", connection),
        card("Backend on another machine", other),
    ]
}
