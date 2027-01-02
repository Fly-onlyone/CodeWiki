//! The pages of the Settings: one for each [`Category`], built from what the
//! app knows and from what the backend says about its own settings
//! (`GET /v1/settings`). Each is a [`Doc`], so a test reads it without a
//! window.
//!
//! A setting the backend keeps can be out of the user's hands here for one
//! of three reasons, and its control then says which: an environment
//! variable of the backend sets it; the backend runs on another machine; or
//! the backend cannot save a key at all.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use cl_client::Origin;
use cl_core::auto_explain::{self, Count};
use cl_core::proposal_review::Mode;
use cl_telemetry::Reporting;
use serde_json::Value;

use crate::doc::{
    Action, Block, Cell, Choice, Column, Doc, Press, SecretState, Span, Table, code, text,
};
use crate::icons;
use crate::motion::MotionPref;
use crate::mui::feedback::Tone;
use crate::settings::{Category, FieldId, Note};
use crate::{update, zoom};

mod backend_page;
mod embedder;

pub use backend_page::job_runs;
use backend_page::*;
pub(crate) use embedder::server_label;
use embedder::*;

/// Where a test of a provider stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Tested {
    #[default]
    Not,
    Running,
    /// What came back: whether it answered, and the line to show.
    Done {
        ok: bool,
        text: String,
    },
}

/// A folder on the list of those kept from coding agents. Whether it still
/// exists is looked up when the list is read, never while a page is drawn:
/// a folder on a share that is offline can take long to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptFolder {
    pub path: PathBuf,
    pub missing: bool,
}

/// Everything the pages read.
pub struct Model<'a> {
    pub theme: &'a str,
    /// Every theme by name, in the order of the theme menu.
    pub themes: &'a [String],
    pub motion: MotionPref,
    /// What the choice in `motion` comes to.
    pub animations_on: bool,
    /// The zoom level, in percent.
    pub zoom: u16,
    /// The backend's settings, once they have arrived.
    pub settings: Option<&'a Value>,
    /// Why they could not be read or changed.
    pub settings_error: Option<&'a str>,
    /// The news beside each field.
    pub notes: &'a HashMap<FieldId, Note>,
    /// The saved secrets whose input is open to take another in their place.
    pub typing: &'a HashSet<FieldId>,
    pub embed_test: &'a Tested,
    /// The embedding job (`GET /v1/embed/job`): the one that runs, or the
    /// last that ran. `None` when there is none.
    pub job: Option<&'a Value>,
    /// The models of the chosen embedding server
    /// (`GET /v1/settings/embed/models`). `None` until they are read.
    pub embed_models: Option<&'a Value>,
    /// The backend in use, and how the app came to it.
    pub backend_url: Option<&'a str>,
    pub origin: Option<Origin>,
    /// The address `CODELORE_URL` names, when it is set.
    pub env_url: Option<&'a str>,
    /// The backend saved in the app's settings, in use or not.
    pub saved_remote: Option<&'a cl_client::Remote>,
    /// The news about the last try to connect to a saved backend.
    pub connect: Option<&'a Note>,
    /// `(name, folder)` of each registered repository.
    pub repos: &'a [(String, String)],
    /// The folders kept from coding agents; the error is the text that says
    /// the list cannot be read.
    pub agents_off: &'a Result<Vec<KeptFolder>, String>,
    /// What the last change to that list answered, when it is worth saying.
    pub agents_note: Option<&'a str>,
    pub update: &'a update::State,
    /// Whether the app looks for updates by itself.
    pub auto_update: bool,
    /// Whether Windows starts the app at sign-in; `None` for a copy that is
    /// not installed, which cannot be started that way.
    pub autostart: Option<bool>,
    /// Whether the app starts on the first page of the repository it opens.
    pub open_last: bool,
    /// Whether the sidebar keeps which of its folders are open.
    pub remember_folders: bool,
    /// Whether the backdrop and its sky of notes are drawn.
    pub backdrop: bool,
    /// Whether the app shows tabs.
    pub tabs: bool,
    /// Whether the switch "Open notes in a new tab" is on.
    pub new_tab: bool,
    /// Whether coding agents explain waiting notes at the start of a session.
    pub auto_explain: bool,
    /// How many notes they explain in a session.
    pub auto_explain_count: Count,
    /// Who decides the proposals of the wiki, as the file says.
    pub proposal_review: Mode,
    /// Whether Approve everything was chosen and waits for its second click.
    pub review_danger_armed: bool,
    /// Whether coding agents may add projects to the list.
    pub agents_open: bool,
    /// Whether coding agents may remove projects from the list.
    pub agents_close: bool,
    /// Whether the hook gives coding agents a file's wiki facts before an edit.
    pub agents_facts: bool,
    /// The level of the app's log, by its name, and the variable that fixes
    /// it, if one does: `CODELORE_LOG`, or the legacy `CODEWIKI_LOG`.
    pub log_level: &'a str,
    pub log_level_env: Option<&'a str>,
    pub logs_dir: &'a str,
    pub data_dir: &'a str,
    /// Whether this build can send error reports, and how; and whether the
    /// user turned them on.
    pub error_reports: Reporting,
    pub error_reports_on: bool,
}

impl Model<'_> {
    /// Whether the backend runs somewhere else than on this machine.
    fn remote(&self) -> bool {
        matches!(self.origin, Some(Origin::Env | Origin::Saved))
    }
}

/// The page of `category`.
pub fn page(category: Category, model: &Model) -> Doc {
    let mut doc = Doc::new(category.label());
    let blocks = match category {
        Category::Appearance => appearance(model),
        Category::Search => search(model),
        Category::Backend => backend(model),
        Category::Repositories => repositories(model),
        Category::Updates => updates(model),
        Category::Keyboard => keyboard(),
        Category::Diagnostics => diagnostics(model),
    };
    doc.blocks = blocks;
    doc
}

fn card(title: &str, body: Vec<Block>) -> Block {
    Block::Card {
        title: title.into(),
        chips: Vec::new(),
        body,
    }
}

fn appearance(model: &Model) -> Vec<Block> {
    vec![
        card(
            "Theme",
            vec![
                Block::Select {
                    label: "Theme".into(),
                    help: Some("Applies at once".into()),
                    options: model
                        .themes
                        .iter()
                        .map(|name| Choice {
                            label: name.clone(),
                            action: Action::Theme(name.clone()),
                            selected: name == model.theme,
                            // The same icon the theme has in the toolbar's
                            // theme menu.
                            icon: Some(icons::for_theme(name)),
                        })
                        .collect(),
                    locked: None,
                    note: None,
                    detail: None,
                    // A theme applies in this process, at once.
                    typeahead: true,
                },
                Block::Text(vec![
                    text("Your own themes load from the "),
                    code("themes"),
                    text(" folder in "),
                    code(format!("%APPDATA%\\{}", cl_core::paths::APP_FOLDER)),
                    text(", in the same JSON format."),
                ]),
                Block::Switch {
                    label: "Background graph".into(),
                    help: Some("Notes and links behind the glass, beside the page".into()),
                    on: model.backdrop,
                    action: Action::Backdrop(!model.backdrop),
                    locked: None,
                },
            ],
        ),
        card(
            "Motion",
            vec![
                Block::Choices {
                    label: "Animations".into(),
                    choices: MotionPref::ALL
                        .into_iter()
                        .map(|pref| Choice {
                            label: pref.label().into(),
                            action: Action::Motion(pref),
                            selected: pref == model.motion,
                            icon: None,
                        })
                        .collect(),
                },
                Block::Text(vec![text(format!(
                    "Animations are {}.",
                    if model.animations_on { "on" } else { "off" }
                ))]),
            ],
        ),
        zoom_card(model),
        tabs_card(model),
        sidebar_card(model),
        startup(model),
    ]
}

/// What the sidebar keeps between runs.
fn sidebar_card(model: &Model) -> Block {
    card(
        "Sidebar",
        vec![
            Block::Switch {
                label: "Remember which folders are collapsed".into(),
                help: Some("For each repository, until the next start".into()),
                on: model.remember_folders,
                action: Action::RememberFolders(!model.remember_folders),
                locked: None,
            },
            Block::Text(vec![text(
                "The buttons beside the repository's name collapse or expand every folder.",
            )]),
        ],
    )
}

/// Whether the app has tabs, and where a note the user opens goes.
fn tabs_card(model: &Model) -> Block {
    card(
        "Tabs",
        vec![
            Block::Switch {
                label: "Tabs".into(),
                help: Some("Off, one view that every note opens in".into()),
                on: model.tabs,
                action: Action::TabsOn(!model.tabs),
                locked: None,
            },
            Block::Switch {
                label: "Open notes in a new tab".into(),
                help: Some("A note already open switches to its tab".into()),
                on: model.tabs && model.new_tab,
                action: Action::NotesInNewTab(!model.new_tab),
                locked: (!model.tabs).then(|| "Turn tabs on first".into()),
            },
            Block::Text(vec![text(
                "Ctrl+click or middle-click a note to open it in a new tab; middle-click a tab to close it. Right-click a tab for more.",
            )]),
        ],
    )
}

/// How large the whole app is drawn.
fn zoom_card(model: &Model) -> Block {
    card(
        "Zoom",
        vec![
            Block::Select {
                label: "Zoom".into(),
                help: Some("The whole window except its title bar".into()),
                options: zoom::LEVELS
                    .into_iter()
                    .map(|level| Choice {
                        label: if level == zoom::DEFAULT {
                            format!("{} (default)", zoom::label(level))
                        } else {
                            zoom::label(level)
                        },
                        action: Action::Zoom(level),
                        selected: level == model.zoom,
                        icon: None,
                    })
                    .collect(),
                locked: None,
                note: None,
                detail: None,
                // The zoom is set in this process, at once.
                typeahead: true,
            },
            Block::Text(vec![
                text("Ctrl+wheel, "),
                code("Ctrl+="),
                text(" and "),
                code("Ctrl+-"),
                text(" zoom in and out; "),
                code("Ctrl+0"),
                text(" goes back to 100%."),
            ]),
        ],
    )
}

/// Where the app starts, whether Windows starts it at sign-in, and what
/// closing the window does: the last two belong together, since an app
/// started that way is seen only as its tray icon.
fn startup(model: &Model) -> Block {
    card(
        "Startup",
        vec![
            Block::Switch {
                label: "Open the last repository".into(),
                help: Some("At start, on its first page instead of Home".into()),
                on: model.open_last,
                action: Action::OpenLast(!model.open_last),
                locked: None,
            },
            Block::Switch {
                label: "Start with Windows".into(),
                help: Some("In the tray, with no window".into()),
                on: model.autostart == Some(true),
                action: Action::Autostart(model.autostart != Some(true)),
                // A build from the sources would leave Windows a program in
                // `target\`, which the next build replaces.
                locked: model
                    .autostart
                    .is_none()
                    .then(|| "Only an installed copy can start with Windows".into()),
            },
            Block::Text(vec![text(
                "Closing the window keeps CodeLore running in the tray, so that agents find its backend at once. Click the tray icon to open the window again; right-click it to quit.",
            )]),
        ],
    )
}

/// What a page that needs the backend's settings shows without them.
fn without_settings(model: &Model) -> Vec<Block> {
    match model.settings_error {
        Some(error) => vec![Block::Alert {
            tone: Tone::Error,
            text: format!("The backend's settings could not be read: {error}"),
            button: None,
        }],
        None => vec![Block::Empty("Reading the backend's settings…".into())],
    }
}

/// Why the setting `entry` describes cannot be changed here, when it cannot.
fn lock(model: &Model, settings: &Value, entry: &Value) -> Option<String> {
    if model.remote() {
        return Some(format!(
            "Set on the backend at {}",
            model.backend_url.unwrap_or("another machine")
        ));
    }
    if settings["writable"] == false {
        return Some("This backend takes its settings from its own environment".into());
    }
    let from_env = entry["source"] == "env" || entry["state"] == "env";
    from_env.then(|| {
        format!(
            "Set by {} in the backend's environment",
            entry["env"].as_str().unwrap_or("a variable")
        )
    })
}

fn entry(settings: &Value, id: FieldId) -> &Value {
    match id.place() {
        Some((section, field)) => &settings[section][field],
        None => &Value::Null,
    }
}

fn field(model: &Model, settings: &Value, id: FieldId, label: &str, help: &str) -> Block {
    Block::Field {
        id,
        label: label.into(),
        help: (!help.is_empty()).then(|| help.to_string()),
        locked: lock(model, settings, entry(settings, id)),
        note: model.notes.get(&id).cloned(),
    }
}

fn secret(model: &Model, settings: &Value, id: FieldId, label: &str, help: &str) -> Block {
    let entry = entry(settings, id);
    let locked = lock(model, settings, entry).or_else(|| {
        // A backend that is not on Windows has nowhere safe to keep a key.
        (settings["secrets"] == "env_only").then(|| {
            format!(
                "This backend cannot save a key; set {} in its environment",
                entry["env"].as_str().unwrap_or("the variable")
            )
        })
    });
    let state = if model.typing.contains(&id) {
        SecretState::Typing
    } else {
        match entry["state"].as_str() {
            Some("saved") => SecretState::Saved {
                hint: entry["hint"].as_str().unwrap_or("").to_string(),
            },
            Some("unreadable") => SecretState::Unreadable,
            _ => SecretState::Empty,
        }
    };
    Block::Secret {
        id,
        label: label.into(),
        help: (!help.is_empty()).then(|| help.to_string()),
        state,
        locked,
        note: model.notes.get(&id).cloned(),
    }
}

/// A select over the `options` the backend lists for `section.provider`.
fn provider(
    model: &Model,
    settings: &Value,
    section: &str,
    label: &str,
    help: &str,
    name: fn(&str) -> &str,
) -> Block {
    select(model, settings, section, "provider", label, help, name)
}

/// A select over the `options` the backend lists for `section.field`.
fn select(
    model: &Model,
    settings: &Value,
    section: &str,
    field: &str,
    label: &str,
    help: &str,
    name: fn(&str) -> &str,
) -> Block {
    let entry = &settings[section][field];
    let chosen = entry["value"].as_str().unwrap_or("");
    Block::Select {
        label: label.into(),
        help: Some(help.into()),
        options: entry["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|option| Choice {
                label: name(option).to_string(),
                action: Action::SetSetting {
                    section: section.into(),
                    field: field.into(),
                    value: Some(option.into()),
                },
                selected: option == chosen,
                icon: None,
            })
            .collect(),
        locked: lock(model, settings, entry),
        note: None,
        detail: None,
        // A choice is a request to the backend.
        typeahead: false,
    }
}

/// Said at the top of a page whose settings belong to another machine.
fn remote_notice(model: &Model) -> Option<Block> {
    model.remote().then(|| Block::Alert {
        tone: Tone::Info,
        text: format!(
            "The backend at {} runs on another machine and takes these settings from its own environment variables. They are shown here and changed there.",
            model.backend_url.unwrap_or("that address")
        ),
        button: None,
    })
}

fn repositories(model: &Model) -> Vec<Block> {
    let mut blocks = Vec::new();
    if model.repos.is_empty() {
        blocks.push(Block::Empty(
            "No repository is registered. Open a folder from Home.".into(),
        ));
    } else {
        let mut table = Table::new([
            Column::new("Repository").weight(0.6),
            Column::new("Folder").weight(1.6),
        ]);
        for (name, path) in model.repos {
            table.row([Cell::text(name), code(path).into()]);
        }
        blocks.push(Block::Table(table));
    }
    blocks.push(auto_explain_card(model));
    blocks.push(proposal_review_card(model));
    blocks.push(agent_projects_card(model));
    blocks.push(agent_facts_card(model));
    blocks.push(agents_card(model));
    blocks
}

/// The switch that lets coding agents explain waiting notes on their own,
/// and, while it is on, how many.
fn auto_explain_card(model: &Model) -> Block {
    let mut body = vec![Block::Switch {
        label: "Explain waiting notes at the start of a session".into(),
        help: Some("Coding agents with the CodeLore plugin explain waiting notes in the background when a session starts, 20 notes per agent. Folders kept from coding agents are skipped.".into()),
        on: model.auto_explain,
        action: Action::AutoExplain(!model.auto_explain),
        locked: None,
    }];
    if model.auto_explain {
        body.push(Block::Select {
            label: "Notes per session".into(),
            help: None,
            options: count_choices(model.auto_explain_count),
            locked: None,
            note: None,
            detail: None,
            // A small file this process writes before the next key.
            typeahead: true,
        });
    }
    card("Auto explaining", body)
}

/// What a choice in the proposal review select does, apart from the files
/// and the window: the app applies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStep {
    /// Show the warning of Approve everything and its button; save nothing.
    Arm,
    /// Save this mode, and take the warning away.
    Save(Mode),
}

/// What `action` asks of the proposal review setting while `current` is in
/// effect; `None` for an action that is not about it. Approve everything is
/// saved only by its confirmation, and only while its warning is showing
/// (`armed`): a confirmation without the warning saves nothing.
pub fn review_step(current: Mode, armed: bool, action: &Action) -> Option<ReviewStep> {
    match action {
        Action::ProposalReview(Mode::ApproveAll) if current == Mode::ApproveAll => None,
        Action::ProposalReview(Mode::ApproveAll) => Some(ReviewStep::Arm),
        Action::ProposalReview(mode) => Some(ReviewStep::Save(*mode)),
        Action::ProposalReviewConfirmed if armed => Some(ReviewStep::Save(Mode::ApproveAll)),
        _ => None,
    }
}

/// What a proposal review mode does, shown under its select.
fn review_detail(mode: Mode) -> &'static str {
    match mode {
        Mode::Ask => "Every proposal waits for you.",
        Mode::Auto => {
            "When a session with the CodeLore plugin starts, a reviewer agent approves what it can check against the code and holds the rest for you, with its reason."
        }
        Mode::ApproveAll => "Every proposal is applied as it is made, with no review.",
    }
}

/// Who decides the proposals of the wiki. Approve everything shows its
/// warning with a second button while it is chosen but not yet saved, and an
/// alert while it is in effect.
fn proposal_review_card(model: &Model) -> Block {
    let choice = |label: &str, mode: Mode| Choice {
        label: label.into(),
        action: Action::ProposalReview(mode),
        selected: mode == model.proposal_review,
        icon: None,
    };
    let mut body = vec![Block::Select {
        label: "Who decides proposals".into(),
        help: Some("Proposals are changes to notes you edited. Only Approve everything deletes notes without asking you. The choice applies to every repository on this machine.".into()),
        options: vec![
            choice("Ask me", Mode::Ask),
            choice("Auto review", Mode::Auto),
            choice("Approve everything (dangerous)", Mode::ApproveAll),
        ],
        locked: None,
        note: None,
        detail: Some(review_detail(model.proposal_review).into()),
        // A dangerous choice is never picked by a key that happens to match.
        typeahead: false,
    }];
    if model.proposal_review == Mode::ApproveAll {
        body.push(Block::Alert {
            tone: Tone::Error,
            text: "Approve everything is on: proposals are applied without review.".into(),
            button: None,
        });
    } else if model.review_danger_armed {
        body.push(Block::Alert {
            tone: Tone::Error,
            text: "Approve everything applies every proposal as it is made, deletions of notes included, with no review by you or an agent. Waiting proposals are approved at the next sync.".into(),
            button: Some(("Turn on anyway".into(), Action::ProposalReviewConfirmed)),
        });
    }
    card("Proposal review", body)
}

/// The two switches for what coding agents may do with the project list.
fn agent_projects_card(model: &Model) -> Block {
    card(
        "Agents and the project list",
        vec![
            Block::Switch {
                label: "Agents may open new projects".into(),
                help: Some("When off, the CodeLore tools answer only in projects that are in your list. Open a new folder from Home to add it.".into()),
                on: model.agents_open,
                action: Action::AgentsOpen(!model.agents_open),
                locked: None,
            },
            Block::Switch {
                label: "Agents may close projects".into(),
                help: Some("Closing removes a project from the list. Nothing on disk is deleted: the folder, its wiki and the index stay.".into()),
                on: model.agents_close,
                action: Action::AgentsClose(!model.agents_close),
                locked: None,
            },
        ],
    )
}

/// The switch for the wiki facts the hook gives an agent before an edit.
fn agent_facts_card(model: &Model) -> Block {
    card(
        "Agents and edits",
        vec![Block::Switch {
            label: "Give agents a file's wiki facts before an edit".into(),
            help: Some("Before an agent's first edit of a file, CodeLore gives it a short card of what the wiki note says about that file, and reminds it once of CodeLore's search tools.".into()),
            on: model.agents_facts,
            action: Action::AgentsFacts(!model.agents_facts),
            locked: None,
        }],
    )
}

/// The counts to choose from, with `current` selected. A count the file holds
/// that is not one of the presets is offered too, in its place by size.
fn count_choices(current: Count) -> Vec<Choice> {
    let mut counts = auto_explain::PRESETS.to_vec();
    if !counts.contains(&current) {
        let at = counts
            .iter()
            .position(|count| match (count, current) {
                (Count::Notes(n), Count::Notes(m)) => *n > m,
                _ => true,
            })
            .unwrap_or(counts.len());
        counts.insert(at, current);
    }
    counts
        .into_iter()
        .map(|count| Choice {
            label: match count {
                Count::All => "Unlimited".into(),
                Count::Notes(n) if count == auto_explain::DEFAULT => format!("{n} (default)"),
                Count::Notes(n) => n.to_string(),
            },
            action: Action::AutoExplainCount(count),
            selected: count == current,
            icon: None,
        })
        .collect()
}

/// The folders kept from coding agents, with what takes one off the list or
/// puts one on it.
fn agents_card(model: &Model) -> Block {
    let mut body = vec![Block::Text(vec![text(
        "Claude Code and Codex get no CodeLore tools in these folders and everything below them, except to open another folder as a project when you ask for it. The app and the command line still work there.",
    )])];
    match model.agents_off {
        // A table, as the repositories above: each path on one line.
        Ok(folders) if !folders.is_empty() => {
            let mut table = Table::new([
                Column::new("Folder").weight(2.0),
                Column::new("").weight(0.6),
                Column::new("").weight(0.4),
            ]);
            for folder in folders {
                let path = folder.path.display().to_string();
                table.row([
                    code(path.clone()).into(),
                    Cell::text(if folder.missing {
                        "Folder not found"
                    } else {
                        ""
                    }),
                    Span::Link {
                        label: "Remove".into(),
                        code: false,
                        action: Action::LetAgentsIn(path),
                    }
                    .into(),
                ]);
            }
            body.push(Block::Table(table));
        }
        Ok(_) => {}
        Err(unreadable) => body.push(Block::Alert {
            tone: Tone::Error,
            text: unreadable.clone(),
            button: Some(("Start a new list".into(), Action::ResetAgentsList)),
        }),
    }
    body.extend(model.agents_note.map(|note| Block::Alert {
        tone: Tone::Info,
        text: note.to_string(),
        button: None,
    }));
    body.push(Block::Buttons(vec![Press::new(
        "Add folder…",
        Action::PickAgentsFolder,
    )]));
    card("Kept from coding agents", body)
}

/// The version, what the last check found, and whether the app checks by
/// itself.
fn updates(model: &Model) -> Vec<Block> {
    use update::State;
    let button = match model.update {
        State::Available(_) => Some(("Install and restart".to_string(), Action::InstallUpdate)),
        State::Idle | State::UpToDate | State::Unavailable(_) => {
            Some(("Check now".to_string(), Action::CheckUpdates))
        }
        State::NotInstalled | State::Checking | State::Installing(_) | State::Installed(_) => None,
    };
    let mut body = vec![Block::Setting {
        label: "Version".into(),
        value: model.update.describe(),
        button,
    }];
    // A development build does not update itself.
    if *model.update != State::NotInstalled {
        body.push(Block::Switch {
            label: "Daily check".into(),
            // Says how often, not when: the check runs at the app's start
            // today, and may come to run while the app stays open.
            help: Some("Looks for a newer release once a day".into()),
            on: model.auto_update,
            action: Action::AutoUpdate(!model.auto_update),
            locked: None,
        });
    }
    vec![card("Updates", body)]
}

fn keyboard() -> Vec<Block> {
    let mut keys = Table::new([
        Column::new("Keys").weight(0.6),
        Column::new("Action").weight(1.6),
    ]);
    for (chord, action) in [
        ("Ctrl+K", "Command palette"),
        ("Ctrl+,", "Settings"),
        ("Ctrl+T", "New tab"),
        ("Ctrl+W", "Close tab"),
        ("Ctrl+Tab", "Next tab"),
        ("Ctrl+Shift+Tab", "Previous tab"),
        ("Alt+Left", "Back"),
        ("Ctrl+F", "Find in the open note"),
        ("Ctrl+B", "Hide or show the sidebar"),
        ("Ctrl+Alt+B", "Hide or show the details pane"),
        ("Ctrl+S", "Save the note being edited"),
        ("Ctrl+=", "Zoom in"),
        ("Ctrl+-", "Zoom out"),
        ("Ctrl+0", "Back to 100%"),
        ("Ctrl+wheel", "Zoom in or out"),
    ] {
        keys.row([Cell::chip(chord, Tone::Neutral), Cell::text(action)]);
    }
    vec![Block::Table(keys)]
}

/// The levels a log can be set to, with what each keeps.
const LOG_LEVELS: [(&str, &str); 5] = [
    ("error", "Errors only"),
    ("warn", "Warnings and errors"),
    ("info", "Info: the usual amount"),
    ("debug", "Debug: every request and call"),
    ("trace", "Trace: everything"),
];

fn diagnostics(model: &Model) -> Vec<Block> {
    vec![
        card(
            "Logs",
            vec![
                Block::Select {
                    label: "App log level".into(),
                    help: Some("What app.log keeps; the backend's log is not changed".into()),
                    options: LOG_LEVELS
                        .into_iter()
                        .map(|(level, label)| Choice {
                            label: label.into(),
                            action: Action::LogLevel(level.into()),
                            selected: level == model.log_level,
                            icon: None,
                        })
                        .collect(),
                    locked: model.log_level_env.map(|name| format!("Set by {name}")),
                    note: None,
                    detail: None,
                    // The level is set in this process, at once.
                    typeahead: true,
                },
                Block::Setting {
                    label: "Logs folder".into(),
                    value: model.logs_dir.into(),
                    button: Some(("Open".into(), Action::OpenLogs)),
                },
                Block::Text(vec![
                    text("Attach "),
                    code("app.log"),
                    text(" and "),
                    code("backend.log"),
                    text(" to a bug report; they name the folders you open."),
                ]),
            ],
        ),
        card(
            "Data",
            vec![
                Block::Setting {
                    label: "Data folder".into(),
                    value: model.data_dir.into(),
                    button: Some(("Open".into(), Action::OpenDataFolder)),
                },
                Block::Text(vec![text(
                    "Holds the indexes, the list of repositories and the saved settings. A wiki itself is in its repository.",
                )]),
            ],
        ),
        error_reports(model),
    ]
}

/// The switch for error reports, which only a build that carries a DSN
/// offers. `SENTRY_DSN` turns them on for a run, whatever the switch says.
fn error_reports(model: &Model) -> Block {
    let (on, locked) = match model.error_reports {
        Reporting::Switch => (model.error_reports_on, None),
        Reporting::Environment => (true, Some(format!("Set by {}", cl_telemetry::DSN_ENV))),
        Reporting::Unavailable => (false, Some("This build has no error reporting".into())),
    };
    card(
        "Error reports",
        vec![
            Block::Switch {
                label: "Send error reports".into(),
                help: Some("Turning them on applies from the next start".into()),
                on,
                action: Action::ErrorReports(!on),
                locked,
            },
            Block::Text(vec![text(
                "A crash or an error of the app, the backend or the agents' bridge goes to the developer through Sentry: what failed, where in the code, the version of CodeLore and of Windows, and the log lines just before it, which can name a repository or a note. Never a file path, note text, a search query or a key. Sentry keeps neither the network address a report comes from nor the city and country of that address.",
            )]),
        ],
    )
}

#[cfg(test)]
mod tests;
