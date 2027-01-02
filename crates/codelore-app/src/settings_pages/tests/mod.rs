use serde_json::json;

use super::*;

mod backend;

/// What a backend on this machine reports before anything is saved.
fn defaults() -> Value {
    json!({
        "secrets": "dpapi",
        "writable": true,
        "embed": {
            "provider": { "value": "local", "source": "default", "env": "CODELORE_EMBED",
                "options": ["local", "lmstudio", "ollama", "llamacpp", "lemonade", "mistralrs", "openai", "none"] },
            "model": { "value": null, "source": "default", "env": "CODELORE_EMBED_MODEL" },
            "name": "local-hash-v1:384", "problem": null,
        },
        "openai": {
            "api_key": { "state": "unset", "hint": "", "env": "OPENAI_API_KEY" },
            "base_url": { "value": "https://api.openai.com/v1", "source": "default", "env": "OPENAI_BASE_URL" },
        },
        "ollama": { "host": { "value": "http://127.0.0.1:11434", "source": "default", "env": "OLLAMA_HOST" } },
        "lmstudio": {
            "url": { "value": "http://127.0.0.1:1234", "source": "default", "env": "CODELORE_LMSTUDIO_URL" },
            "api_key": { "state": "unset", "hint": "", "env": "CODELORE_LMSTUDIO_KEY" },
        },
        "llamacpp": {
            "url": { "value": "http://127.0.0.1:9931", "source": "default", "env": "CODELORE_LLAMACPP_URL" },
            "api_key": { "state": "unset", "hint": "", "env": "CODELORE_LLAMACPP_KEY" },
        },
        "lemonade": {
            "url": { "value": "http://127.0.0.1:13305", "source": "default", "env": "CODELORE_LEMONADE_URL" },
            "api_key": { "state": "unset", "hint": "", "env": "CODELORE_LEMONADE_KEY" },
        },
        "mistralrs": {
            "url": { "value": "http://127.0.0.1:1234", "source": "default", "env": "CODELORE_MISTRALRS_URL" },
        },
    })
}

/// Owns what a [`Model`] borrows.
struct Fixture {
    themes: Vec<String>,
    settings: Option<Value>,
    error: Option<String>,
    job: Option<Value>,
    embed_models: Option<Value>,
    notes: HashMap<FieldId, Note>,
    typing: HashSet<FieldId>,
    embed_test: Tested,
    url: Option<String>,
    origin: Option<Origin>,
    env_url: Option<String>,
    saved: Option<cl_client::Remote>,
    connect: Option<Note>,
    repos: Vec<(String, String)>,
    agents_off: Result<Vec<KeptFolder>, String>,
    agents_note: Option<String>,
    update: update::State,
    auto_update: bool,
    autostart: Option<bool>,
    open_last: bool,
    remember_folders: bool,
    backdrop: bool,
    tabs: bool,
    new_tab: bool,
    auto_explain: bool,
    auto_explain_count: Count,
    proposal_review: Mode,
    review_danger_armed: bool,
    agents_open: bool,
    agents_close: bool,
    agents_facts: bool,
    log_level_env: Option<&'static str>,
    error_reports: Reporting,
    error_reports_on: bool,
}

impl Fixture {
    fn new() -> Self {
        Self {
            themes: vec!["Solarized Dark".into(), "Nord".into()],
            settings: Some(defaults()),
            error: None,
            job: None,
            embed_models: None,
            notes: HashMap::new(),
            typing: HashSet::new(),
            embed_test: Tested::Not,
            url: Some("http://127.0.0.1:7411".into()),
            origin: Some(Origin::Local),
            env_url: None,
            saved: None,
            connect: None,
            repos: vec![("demo".into(), "C:/demo".into())],
            agents_off: Ok(Vec::new()),
            agents_note: None,
            update: update::State::UpToDate,
            auto_update: true,
            autostart: Some(false),
            open_last: false,
            remember_folders: true,
            backdrop: true,
            tabs: true,
            new_tab: false,
            auto_explain: true,
            auto_explain_count: auto_explain::DEFAULT,
            proposal_review: Mode::Ask,
            review_danger_armed: false,
            agents_open: cl_core::agent_projects::OPEN_DEFAULT,
            agents_close: cl_core::agent_projects::CLOSE_DEFAULT,
            agents_facts: cl_core::agent_facts::DEFAULT,
            log_level_env: None,
            error_reports: Reporting::Switch,
            error_reports_on: false,
        }
    }

    fn page(&self, category: Category) -> Doc {
        page(
            category,
            &Model {
                theme: "Nord",
                themes: &self.themes,
                motion: MotionPref::Reduced,
                animations_on: false,
                zoom: 125,
                settings: self.settings.as_ref(),
                settings_error: self.error.as_deref(),
                notes: &self.notes,
                typing: &self.typing,
                embed_test: &self.embed_test,
                job: self.job.as_ref(),
                embed_models: self.embed_models.as_ref(),
                backend_url: self.url.as_deref(),
                origin: self.origin,
                env_url: self.env_url.as_deref(),
                saved_remote: self.saved.as_ref(),
                connect: self.connect.as_ref(),
                repos: &self.repos,
                agents_off: &self.agents_off,
                agents_note: self.agents_note.as_deref(),
                update: &self.update,
                auto_update: self.auto_update,
                autostart: self.autostart,
                open_last: self.open_last,
                remember_folders: self.remember_folders,
                backdrop: self.backdrop,
                tabs: self.tabs,
                new_tab: self.new_tab,
                auto_explain: self.auto_explain,
                auto_explain_count: self.auto_explain_count,
                proposal_review: self.proposal_review,
                review_danger_armed: self.review_danger_armed,
                agents_open: self.agents_open,
                agents_close: self.agents_close,
                agents_facts: self.agents_facts,
                log_level: "info",
                log_level_env: self.log_level_env,
                logs_dir: "C:/data/logs",
                data_dir: "C:/data",
                error_reports: self.error_reports,
                error_reports_on: self.error_reports_on,
            },
        )
    }
}

fn set(section: &str, value: &str) -> Action {
    Action::SetSetting {
        section: section.into(),
        field: "provider".into(),
        value: Some(value.into()),
    }
}

#[test]
fn every_category_has_a_page_under_its_own_name() {
    let fixture = Fixture::new();
    for category in Category::ALL {
        let doc = fixture.page(category);
        assert_eq!(doc.title, category.label());
        assert!(!doc.blocks.is_empty(), "{category:?}");
    }
}

#[test]
fn typing_chooses_only_in_selects_whose_choice_stays_on_this_machine() {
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
    let (mut typed, mut sent) = (Vec::new(), Vec::new());
    for category in Category::ALL {
        for block in fixture.page(category).flat() {
            let Block::Select {
                label,
                options,
                typeahead,
                ..
            } = block
            else {
                continue;
            };
            // A choice sent to the backend answers later, in any order:
            // one per typed key could leave the backend on another
            // choice than the control shows.
            let to_backend = options
                .iter()
                .any(|option| matches!(option.action, Action::SetSetting { .. }));
            assert!(!(to_backend && *typeahead), "{label}");
            if to_backend {
                sent.push(label.clone());
            }
            if *typeahead {
                typed.push(label.clone());
            }
        }
    }
    typed.sort();
    assert_eq!(
        typed,
        ["App log level", "Notes per session", "Theme", "Zoom"]
    );
    assert!(sent.iter().any(|label| label == "Model"), "{sent:?}");
    assert!(sent.len() >= 2, "{sent:?}");
}

#[test]
fn the_start_with_windows_is_offered_only_to_an_installed_copy() {
    let mut fixture = Fixture::new();
    let off = fixture.page(Category::Appearance);
    assert!(
        off.words().contains("Start with Windows: off"),
        "{}",
        off.words()
    );
    assert!(off.words().contains("In the tray, with no window"));
    assert!(off.actions().contains(&Action::Autostart(true)));

    fixture.autostart = Some(true);
    let on = fixture.page(Category::Appearance);
    assert!(on.words().contains("Start with Windows: on"));
    assert!(on.actions().contains(&Action::Autostart(false)));

    // A build from the sources says why its switch is locked.
    fixture.autostart = None;
    let dev = fixture.page(Category::Appearance);
    assert!(
        dev.words()
            .contains("Only an installed copy can start with Windows"),
        "{}",
        dev.words()
    );
    // Whoever closes the window is told where the app went.
    for page in [off, on, dev] {
        assert!(
            page.words()
                .contains("Closing the window keeps CodeLore running in the tray")
        );
    }
}

#[test]
fn the_last_repository_can_be_opened_at_start() {
    let mut fixture = Fixture::new();
    let off = fixture.page(Category::Appearance);
    assert!(
        off.words().contains("Open the last repository: off"),
        "{}",
        off.words()
    );
    assert!(
        off.words()
            .contains("At start, on its first page instead of Home")
    );
    assert!(off.actions().contains(&Action::OpenLast(true)));

    // An app built from the sources can do it too.
    fixture.open_last = true;
    fixture.autostart = None;
    let on = fixture.page(Category::Appearance);
    assert!(on.words().contains("Open the last repository: on"));
    assert!(on.actions().contains(&Action::OpenLast(false)));
}

#[test]
fn the_sidebar_remembers_its_folders_until_turned_off() {
    let mut fixture = Fixture::new();
    let on = fixture.page(Category::Appearance);
    assert!(
        on.words()
            .contains("Remember which folders are collapsed: on"),
        "{}",
        on.words()
    );
    assert!(
        on.words()
            .contains("For each repository, until the next start")
    );
    assert!(on.actions().contains(&Action::RememberFolders(false)));

    fixture.remember_folders = false;
    let off = fixture.page(Category::Appearance);
    assert!(
        off.words()
            .contains("Remember which folders are collapsed: off")
    );
    assert!(off.actions().contains(&Action::RememberFolders(true)));
}

#[test]
fn the_background_graph_can_be_turned_off_and_on() {
    let mut fixture = Fixture::new();
    let on = fixture.page(Category::Appearance);
    assert!(
        on.words().contains("Background graph: on"),
        "{}",
        on.words()
    );
    assert!(
        on.words()
            .contains("Notes and links behind the glass, beside the page")
    );
    assert!(on.actions().contains(&Action::Backdrop(false)));

    fixture.backdrop = false;
    let off = fixture.page(Category::Appearance);
    assert!(off.words().contains("Background graph: off"));
    assert!(off.actions().contains(&Action::Backdrop(true)));
}

#[test]
fn tabs_can_be_turned_off_and_notes_sent_to_new_tabs() {
    let mut fixture = Fixture::new();
    let start = fixture.page(Category::Appearance);
    let words = start.words();
    assert!(words.contains("Tabs: on"), "{words}");
    assert!(words.contains("Open notes in a new tab: off"), "{words}");
    assert!(start.actions().contains(&Action::TabsOn(false)));
    assert!(start.actions().contains(&Action::NotesInNewTab(true)));

    fixture.new_tab = true;
    let new_tab = fixture.page(Category::Appearance);
    assert!(new_tab.words().contains("Open notes in a new tab: on"));
    assert!(new_tab.actions().contains(&Action::NotesInNewTab(false)));

    // Without tabs there is no new tab to open: the switch is off and
    // locked, whatever it was.
    fixture.tabs = false;
    let off = fixture.page(Category::Appearance);
    let words = off.words();
    assert!(words.contains("Tabs: off"), "{words}");
    assert!(words.contains("Open notes in a new tab: off"), "{words}");
    assert!(words.contains("Turn tabs on first"), "{words}");
    assert!(off.actions().contains(&Action::TabsOn(true)));
    assert!(
        !off.actions()
            .iter()
            .any(|action| matches!(action, Action::NotesInNewTab(_)))
    );
}

#[test]
fn repositories_offers_the_auto_explaining_switch() {
    let mut fixture = Fixture::new();
    let on = fixture.page(Category::Repositories);
    let words = on.words();
    assert!(words.contains("Auto explaining"), "{words}");
    assert!(
        words.contains("Explain waiting notes at the start of a session: on"),
        "{words}"
    );
    assert!(
        words.contains(
            "explain waiting notes in the background when a session starts, 20 notes per agent"
        ),
        "{words}"
    );
    assert!(!words.contains("up to 20"), "{words}");
    assert!(on.actions().contains(&Action::AutoExplain(false)));

    fixture.auto_explain = false;
    let off = fixture.page(Category::Repositories);
    assert!(
        off.words()
            .contains("Explain waiting notes at the start of a session: off")
    );
    assert!(off.actions().contains(&Action::AutoExplain(true)));
}

type Alert = (Tone, String, Option<(String, Action)>);

fn alert_texts(doc: &Doc) -> Vec<Alert> {
    doc.blocks
        .iter()
        .flat_map(|block| match block {
            Block::Card { body, .. } => body.iter().collect::<Vec<_>>(),
            other => vec![other],
        })
        .filter_map(|block| match block {
            Block::Alert { tone, text, button } => Some((*tone, text.clone(), button.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn repositories_offers_the_proposal_review_select() {
    let mut fixture = Fixture::new();
    let ask = fixture.page(Category::Repositories);
    let words = ask.words();
    assert!(words.contains("Proposal review"), "{words}");
    assert!(
        words.contains(
            "Who decides proposals: Ask me (Ask me / Auto review / Approve everything (dangerous))"
        ),
        "{words}"
    );
    assert!(
        words.contains("Only Approve everything deletes notes without asking you."),
        "{words}"
    );
    assert!(
        words.contains("applies to every repository on this machine"),
        "{words}"
    );
    // Under the select: what the mode in effect does, and only that one.
    assert!(words.contains("Every proposal waits for you."), "{words}");
    assert!(!words.contains("reviewer agent"), "{words}");
    let actions = ask.actions();
    for mode in [Mode::Ask, Mode::Auto, Mode::ApproveAll] {
        assert!(actions.contains(&Action::ProposalReview(mode)), "{mode:?}");
    }
    // Nothing to warn about while Ask is in effect.
    assert!(alert_texts(&ask).is_empty());

    fixture.proposal_review = Mode::Auto;
    let auto = fixture.page(Category::Repositories);
    assert!(
        auto.words()
            .contains("Who decides proposals: Auto review ("),
        "{}",
        auto.words()
    );
    assert!(
        auto.words()
            .contains("a reviewer agent approves what it can check against the code"),
        "{}",
        auto.words()
    );
    assert!(!auto.words().contains("Every proposal waits for you."));
    assert!(alert_texts(&auto).is_empty());
}

#[test]
fn choosing_approve_everything_arms_it_and_only_the_confirmation_saves_it() {
    // The choice by itself saves nothing.
    assert_eq!(
        review_step(Mode::Ask, false, &Action::ProposalReview(Mode::ApproveAll)),
        Some(ReviewStep::Arm)
    );
    assert_eq!(
        review_step(Mode::Auto, false, &Action::ProposalReview(Mode::ApproveAll)),
        Some(ReviewStep::Arm)
    );
    // The other two are saved at once.
    assert_eq!(
        review_step(Mode::Ask, false, &Action::ProposalReview(Mode::Auto)),
        Some(ReviewStep::Save(Mode::Auto))
    );
    assert_eq!(
        review_step(Mode::Auto, false, &Action::ProposalReview(Mode::Ask)),
        Some(ReviewStep::Save(Mode::Ask))
    );
    assert_eq!(
        review_step(Mode::Ask, true, &Action::ProposalReviewConfirmed),
        Some(ReviewStep::Save(Mode::ApproveAll))
    );
    // A confirmation without the warning showing saves nothing.
    for current in [Mode::Ask, Mode::Auto, Mode::ApproveAll] {
        assert_eq!(
            review_step(current, false, &Action::ProposalReviewConfirmed),
            None,
            "{current:?}"
        );
    }
    // Already in effect: nothing to arm. Another action: not its business.
    assert_eq!(
        review_step(
            Mode::ApproveAll,
            false,
            &Action::ProposalReview(Mode::ApproveAll)
        ),
        None
    );
    assert_eq!(review_step(Mode::Ask, true, &Action::Reconnect), None);

    let mut fixture = Fixture::new();
    fixture.review_danger_armed = true;
    let armed = fixture.page(Category::Repositories);
    let alerts = alert_texts(&armed);
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    let (tone, text, button) = &alerts[0];
    assert_eq!(*tone, Tone::Error);
    assert!(
        text.contains("applies every proposal as it is made"),
        "{text}"
    );
    assert!(text.contains("deletions of notes included"), "{text}");
    assert!(
        text.contains("Waiting proposals are approved at the next sync."),
        "{text}"
    );
    assert_eq!(
        button,
        &Some((
            "Turn on anyway".to_string(),
            Action::ProposalReviewConfirmed
        ))
    );
    // The select still shows the mode in effect.
    assert!(
        armed.words().contains("Who decides proposals: Ask me ("),
        "{}",
        armed.words()
    );
}

#[test]
fn approve_everything_in_effect_shows_the_error_alert_without_a_button() {
    let mut fixture = Fixture::new();
    fixture.proposal_review = Mode::ApproveAll;
    // A stale arming does not add the second warning.
    fixture.review_danger_armed = true;
    let doc = fixture.page(Category::Repositories);
    let alerts = alert_texts(&doc);
    assert_eq!(
        alerts,
        vec![(
            Tone::Error,
            "Approve everything is on: proposals are applied without review.".to_string(),
            None
        )]
    );
    assert!(
        doc.words()
            .contains("Who decides proposals: Approve everything (dangerous) ("),
        "{}",
        doc.words()
    );
}

#[test]
fn repositories_offers_the_two_switches_for_the_project_list() {
    let mut fixture = Fixture::new();
    // What nobody chose: agents open projects, and do not close them.
    let doc = fixture.page(Category::Repositories);
    let words = doc.words();
    assert!(words.contains("Agents and the project list"), "{words}");
    assert!(
        words.contains("Agents may open new projects: on"),
        "{words}"
    );
    assert!(words.contains("Agents may close projects: off"), "{words}");
    assert!(
        words.contains("answer only in projects that are in your list"),
        "{words}"
    );
    assert!(
        words.contains("Nothing on disk is deleted: the folder, its wiki and the index stay."),
        "{words}"
    );
    let actions = doc.actions();
    assert!(actions.contains(&Action::AgentsOpen(false)));
    assert!(actions.contains(&Action::AgentsClose(true)));
    assert!(
        words.contains("Give agents a file's wiki facts before an edit: on"),
        "{words}"
    );
    assert!(
        words.contains("what the wiki note says about that file"),
        "{words}"
    );
    assert!(actions.contains(&Action::AgentsFacts(false)));

    fixture.agents_open = false;
    fixture.agents_close = true;
    fixture.agents_facts = false;
    let doc = fixture.page(Category::Repositories);
    let words = doc.words();
    assert!(
        words.contains("Agents may open new projects: off"),
        "{words}"
    );
    assert!(words.contains("Agents may close projects: on"), "{words}");
    let actions = doc.actions();
    assert!(actions.contains(&Action::AgentsOpen(true)));
    assert!(actions.contains(&Action::AgentsClose(false)));
    assert!(
        words.contains("Give agents a file's wiki facts before an edit: off"),
        "{words}"
    );
    assert!(actions.contains(&Action::AgentsFacts(true)));
}

#[test]
fn the_count_of_notes_shows_only_while_auto_explaining_is_on() {
    let mut fixture = Fixture::new();
    let on = fixture.page(Category::Repositories);
    assert!(
        on.words().contains(
            "Notes per session: 20 (default) (5 / 10 / 20 (default) / 50 / 100 / Unlimited)"
        ),
        "{}",
        on.words()
    );
    for count in auto_explain::PRESETS {
        assert!(
            on.actions().contains(&Action::AutoExplainCount(count)),
            "{count:?}"
        );
    }

    fixture.auto_explain_count = Count::All;
    let all = fixture.page(Category::Repositories);
    assert!(
        all.words().contains("Notes per session: Unlimited ("),
        "{}",
        all.words()
    );

    // The count is kept while the switch is off, but not offered.
    fixture.auto_explain = false;
    let off = fixture.page(Category::Repositories);
    assert!(
        !off.words().contains("Notes per session"),
        "{}",
        off.words()
    );
    assert!(
        !off.actions()
            .iter()
            .any(|action| matches!(action, Action::AutoExplainCount(_)))
    );
}

#[test]
fn a_count_from_the_file_that_is_no_preset_is_offered_in_its_place() {
    let labels = |current| {
        count_choices(current)
            .into_iter()
            .map(|choice| (choice.label, choice.selected))
            .collect::<Vec<_>>()
    };
    let choices = labels(Count::Notes(37));
    assert_eq!(choices.len(), 7);
    assert_eq!(choices[3], ("37".to_string(), true));
    assert_eq!(choices[4].0, "50");
    assert_eq!(choices.iter().filter(|(_, selected)| *selected).count(), 1);
    let choices = labels(Count::Notes(500));
    assert_eq!(choices[5], ("500".to_string(), true));
    assert_eq!(choices[6].0, "Unlimited");
    let choices = labels(Count::Notes(1));
    assert_eq!(choices[0], ("1".to_string(), true));
}

#[test]
fn appearance_offers_every_theme_and_animation_choice() {
    let doc = Fixture::new().page(Category::Appearance);
    let words = doc.words();
    assert!(
        words.contains("Theme: Nord (Solarized Dark / Nord)"),
        "{words}"
    );
    assert!(words.contains("Your own themes load from the themes folder"));
    assert!(words.contains("Animations: follow Windows / reduced / full"));
    assert!(words.contains("Animations are off."));
    let actions = doc.actions();
    assert!(actions.contains(&Action::Theme("Solarized Dark".into())));
    // Every theme has the icon it has in the theme menu; the other
    // selects have none.
    for block in doc.flat() {
        if let Block::Select { options, .. } = block {
            for option in options {
                let themed = matches!(option.action, Action::Theme(_));
                assert_eq!(option.icon.is_some(), themed, "{}", option.label);
                if themed {
                    assert_eq!(option.icon, Some(icons::for_theme(&option.label)));
                }
            }
        }
    }
    for pref in MotionPref::ALL {
        assert!(actions.contains(&Action::Motion(pref)));
    }
}

#[test]
fn the_appearance_page_offers_every_zoom_level() {
    let doc = Fixture::new().page(Category::Appearance);
    let zoom = doc
        .flat()
        .into_iter()
        .find_map(|block| match block {
            Block::Select { label, options, .. } if label == "Zoom" => Some(options.clone()),
            _ => None,
        })
        .expect("a zoom select");
    let levels: Vec<Action> = zoom.iter().map(|option| option.action.clone()).collect();
    let expected: Vec<Action> = zoom::LEVELS.into_iter().map(Action::Zoom).collect();
    assert_eq!(levels, expected);
    // The fixture is at 125%, and only that level is chosen.
    let chosen: Vec<&str> = zoom
        .iter()
        .filter(|option| option.selected)
        .map(|option| option.label.as_str())
        .collect();
    assert_eq!(chosen, ["125%"]);
    assert!(zoom.iter().any(|option| option.label == "100% (default)"));
}

const AGENTS_LINE: &str = "Claude Code and Codex get no CodeLore tools in these folders and everything below them, except to open another folder as a project when you ask for it. The app and the command line still work there.";

fn missing_folder() -> PathBuf {
    std::env::temp_dir().join("codelore-no-such-folder-for-a-test")
}

#[test]
fn agents_card_lists_entries_with_remove() {
    let mut fixture = Fixture::new();
    let here = std::env::temp_dir();
    fixture.agents_off = Ok(vec![KeptFolder {
        path: here.clone(),
        missing: false,
    }]);
    let doc = fixture.page(Category::Repositories);
    let words = doc.words();
    assert!(words.contains("Kept from coding agents"), "{words}");
    assert!(words.contains(AGENTS_LINE), "{words}");
    assert!(
        words.contains(&format!("{} |  | Remove", here.display())),
        "{words}"
    );
    assert!(!words.contains("Folder not found"), "{words}");
    let actions = doc.actions();
    assert!(actions.contains(&Action::LetAgentsIn(here.display().to_string())));
    assert!(actions.contains(&Action::PickAgentsFolder));
    assert!(!actions.contains(&Action::ResetAgentsList));
}

#[test]
fn agents_card_offers_add_folder_when_empty() {
    let mut fixture = Fixture::new();
    fixture.agents_off = Ok(Vec::new());
    // The card stands even where no repository is registered.
    fixture.repos.clear();
    // Auto explaining off, so its card offers the switch alone.
    fixture.auto_explain = false;
    let doc = fixture.page(Category::Repositories);
    let words = doc.words();
    assert!(words.contains("Kept from coding agents"), "{words}");
    assert!(words.contains(AGENTS_LINE), "{words}");
    assert!(words.contains("Add folder…"), "{words}");
    assert_eq!(
        doc.actions(),
        [
            Action::AutoExplain(true),
            Action::ProposalReview(Mode::Ask),
            Action::ProposalReview(Mode::Auto),
            Action::ProposalReview(Mode::ApproveAll),
            Action::AgentsOpen(false),
            Action::AgentsClose(true),
            Action::AgentsFacts(false),
            Action::PickAgentsFolder
        ]
    );
}

#[test]
fn agents_card_shows_a_broken_list_with_reset() {
    let mut fixture = Fixture::new();
    let unreadable =
        cl_core::agents_off::unreadable(std::path::Path::new("C:/data/agents-off.json"));
    fixture.agents_off = Err(unreadable.clone());
    let doc = fixture.page(Category::Repositories);
    let words = doc.words();
    assert!(words.contains(&unreadable), "{words}");
    assert!(doc.actions().contains(&Action::ResetAgentsList));
    assert!(
        doc.actions()
            .iter()
            .all(|action| !matches!(action, Action::LetAgentsIn(_)))
    );
}

#[test]
fn agents_card_marks_a_missing_folder() {
    let mut fixture = Fixture::new();
    let gone = missing_folder();
    fixture.agents_off = Ok(vec![KeptFolder {
        path: gone.clone(),
        missing: true,
    }]);
    let words = fixture.page(Category::Repositories).words();
    assert!(
        words.contains(&format!("{} | Folder not found | Remove", gone.display())),
        "{words}"
    );
}

#[test]
fn repositories_are_listed_with_their_folders() {
    let mut fixture = Fixture::new();
    let doc = fixture.page(Category::Repositories);
    assert_eq!(doc.tables()[0].plain(), [["demo", "C:/demo"]]);
    fixture.repos.clear();
    assert!(
        fixture
            .page(Category::Repositories)
            .words()
            .contains("No repository is registered")
    );
}

fn updates_with(state: update::State, auto: bool) -> Doc {
    let mut fixture = Fixture::new();
    fixture.update = state;
    fixture.auto_update = auto;
    fixture.page(Category::Updates)
}

#[test]
fn updates_offer_what_the_state_allows() {
    let version = cl_core::VERSION;

    let checked = updates_with(update::State::UpToDate, true);
    assert!(
        checked
            .words()
            .contains(&format!("Version: {version}, the latest version"))
    );
    assert!(checked.words().contains("Daily check: on"));
    assert!(checked.actions().contains(&Action::CheckUpdates));
    // A click on the switch turns the check off.
    assert!(checked.actions().contains(&Action::AutoUpdate(false)));

    let release = cl_update::Release {
        version: cl_update::Version::new(9, 0, 0),
        zip_name: "CodeLore-9.0.0-windows-x64.zip".into(),
        zip_url: String::new(),
        sha256_url: String::new(),
    };
    let available = updates_with(update::State::Available(release), false);
    assert!(
        available
            .words()
            .contains(&format!("Version: {version}; 9.0.0 is available"))
    );
    assert!(available.words().contains("Daily check: off"));
    assert!(available.actions().contains(&Action::InstallUpdate));
    assert!(!available.actions().contains(&Action::CheckUpdates));
    assert!(available.actions().contains(&Action::AutoUpdate(true)));

    // Nothing to press while a check or an install runs.
    let busy = updates_with(update::State::Checking, true);
    assert!(
        busy.actions()
            .iter()
            .all(|a| !matches!(a, Action::CheckUpdates | Action::InstallUpdate))
    );

    // A development build says so, and offers neither a check nor the
    // daily setting.
    let dev = updates_with(update::State::NotInstalled, true);
    assert!(dev.words().contains("development build"));
    assert!(
        dev.actions()
            .iter()
            .all(|a| !matches!(a, Action::CheckUpdates | Action::AutoUpdate(_)))
    );
}

#[test]
fn the_keyboard_page_lists_every_shortcut_the_app_binds() {
    let words = Fixture::new().page(Category::Keyboard).words();
    for line in [
        "Ctrl+K | Command palette",
        "Ctrl+, | Settings",
        "Ctrl+T | New tab",
        "Ctrl+W | Close tab",
        "Ctrl+Tab | Next tab",
        "Ctrl+Shift+Tab | Previous tab",
        "Alt+Left | Back",
        "Ctrl+F | Find in the open note",
        "Ctrl+B | Hide or show the sidebar",
        "Ctrl+Alt+B | Hide or show the details pane",
        "Ctrl+S | Save the note being edited",
        "Ctrl+= | Zoom in",
        "Ctrl+- | Zoom out",
        "Ctrl+0 | Back to 100%",
        "Ctrl+wheel | Zoom in or out",
    ] {
        assert!(words.contains(line), "{line}");
    }
}

#[test]
fn diagnostics_offer_the_log_level_and_the_two_folders() {
    let mut fixture = Fixture::new();
    let doc = fixture.page(Category::Diagnostics);
    let words = doc.words();
    assert!(
        words.contains("App log level: Info: the usual amount ("),
        "{words}"
    );
    assert!(words.contains("Logs folder: C:/data/logs"));
    assert!(words.contains("Data folder: C:/data"));
    assert!(words.contains("Attach app.log and backend.log to a bug report"));
    let actions = doc.actions();
    for level in ["error", "warn", "info", "debug", "trace"] {
        assert!(actions.contains(&Action::LogLevel(level.into())), "{level}");
    }
    assert!(actions.contains(&Action::OpenLogs));
    assert!(actions.contains(&Action::OpenDataFolder));

    // The variable fixes the level for this run.
    fixture.log_level_env = Some("CODELORE_LOG");
    let doc = fixture.page(Category::Diagnostics);
    assert!(doc.words().contains("[Set by CODELORE_LOG]"));
    // Set under the legacy name alone: that name is the one given.
    fixture.log_level_env = Some("CODEWIKI_LOG");
    let words = fixture.page(Category::Diagnostics).words();
    assert!(words.contains("[Set by CODEWIKI_LOG]"), "{words}");
    assert!(!words.contains("CODELORE_LOG"), "{words}");
    assert!(
        !doc.actions()
            .iter()
            .any(|a| matches!(a, Action::LogLevel(_)))
    );
}

#[test]
fn error_reports_are_off_until_the_user_turns_them_on() {
    let mut fixture = Fixture::new();
    let off = fixture.page(Category::Diagnostics);
    let words = off.words();
    assert!(words.contains("Send error reports: off"), "{words}");
    assert!(words.contains("Never a file path, note text, a search query or a key."));
    assert!(off.actions().contains(&Action::ErrorReports(true)));

    fixture.error_reports_on = true;
    let on = fixture.page(Category::Diagnostics);
    assert!(on.words().contains("Send error reports: on"));
    assert!(on.actions().contains(&Action::ErrorReports(false)));
}

#[test]
fn error_reports_cannot_be_switched_where_the_build_or_the_environment_decides() {
    let mut fixture = Fixture::new();
    fixture.error_reports = Reporting::Unavailable;
    let doc = fixture.page(Category::Diagnostics);
    assert!(doc.words().contains("[This build has no error reporting]"));
    assert!(
        !doc.actions()
            .iter()
            .any(|a| matches!(a, Action::ErrorReports(_)))
    );

    fixture.error_reports = Reporting::Environment;
    let doc = fixture.page(Category::Diagnostics);
    assert!(doc.words().contains("Send error reports: on"));
    assert!(doc.words().contains("[Set by SENTRY_DSN]"));
}
