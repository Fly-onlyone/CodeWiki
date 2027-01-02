use crate::*;

impl AppView {
    /// Fetch one analysis from the backend and show it as a generated page.
    pub(crate) fn open_report(
        &mut self,
        title: &'static str,
        route: &'static str,
        render: fn(&Value) -> Doc,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading",
            cx,
            move |b| b.get(&format!("/v1/repos/{}/{route}", repo.id)),
            move |this, data, _| {
                this.set_page(
                    Page::Generated {
                        title: title.into(),
                        doc: Rc::new(render(&data)),
                    },
                    true,
                );
            },
        );
    }

    /// The coverage page. A repository with no report is a state, not a
    /// failure: the backend answers 404, and the page says how to add one.
    pub(crate) fn open_coverage(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading",
            cx,
            move |b| b.get_optional(&format!("/v1/repos/{}/coverage", repo.id)),
            |this, report, _| {
                let doc = match report {
                    Some(report) => pages::coverage_page(&report),
                    None => pages::no_coverage_page(),
                };
                this.set_page(
                    Page::Generated {
                        title: "Coverage".into(),
                        doc: Rc::new(doc),
                    },
                    true,
                );
            },
        );
    }

    /// Like [`Self::open_report`], for a route that spans every repository.
    pub(crate) fn open_global(
        &mut self,
        title: &'static str,
        route: &'static str,
        render: fn(&Value) -> Doc,
        cx: &mut Context<Self>,
    ) {
        self.run(
            "Loading",
            cx,
            move |b| b.get(route),
            move |this, data, _| {
                this.set_page(
                    Page::Generated {
                        title: title.into(),
                        doc: Rc::new(render(&data)),
                    },
                    true,
                );
            },
        );
    }

    /// The file of the note at the vault path `path` on this machine, when
    /// the repository is local.
    pub(crate) fn note_file(&self, path: &str) -> Option<std::path::PathBuf> {
        let file = std::path::Path::new(&self.repo.as_ref()?.path)
            .join(cl_core::VAULT_DIR)
            .join(path);
        file.is_file().then_some(file)
    }

    pub(crate) fn go_back(&mut self, cx: &mut Context<Self>) {
        // The settings fill the window: with no page before them (the app
        // was started on them) Back must still lead somewhere.
        if self.history.is_empty() && self.on_settings_page() {
            self.leave_settings(cx);
            return;
        }
        if self.history.is_empty() || !self.can_leave() {
            cx.notify();
            return;
        }
        if let Some(page) = self.history.pop() {
            self.page = page;
            self.show_page();
            cx.notify();
        }
    }

    pub(crate) fn open_note(
        &mut self,
        path_or_name: String,
        remember: bool,
        cx: &mut Context<Self>,
    ) {
        self.open_note_as(path_or_name, Place::Here { remember }, false, cx);
    }

    /// Open a note the user asked for: in a tab of its own when the setting
    /// or the click (`new_tab`) says so, else in the tab that shows. A note
    /// that a tab already shows switches to that tab.
    pub(crate) fn open_note_for_user(
        &mut self,
        path_or_name: String,
        new_tab: bool,
        cx: &mut Context<Self>,
    ) {
        let wanted = tab_prefs::tabs(cx)
            && (new_tab || tab_prefs::new_tab(cx))
            // A tab with nothing to keep takes the note itself.
            && !matches!(self.page, Page::Message(_) | Page::Notice(_));
        if !wanted {
            self.open_note(path_or_name, true, cx);
        } else if let Some(index) = self.tab_with_note(&path_or_name) {
            self.activate_tab(index, cx);
        } else {
            self.open_note_as(path_or_name, Place::NewTab, false, cx);
        }
    }

    /// Switch the note on the page between the whole note and the view a
    /// coding agent gets. It is the same page, so Back does not lead to the
    /// other view.
    pub(crate) fn toggle_agent_view(&mut self, cx: &mut Context<Self>) {
        let Page::Note { path, agent, .. } = &self.page else {
            return;
        };
        let (path, agent) = (path.clone(), *agent);
        self.open_note_as(path, Place::Here { remember: false }, !agent, cx);
    }

    /// Open a note: whole, or with `agent` as a coding agent reads it.
    pub(crate) fn open_note_as(
        &mut self,
        path_or_name: String,
        place: Place,
        agent: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let view = if agent { "&view=agent" } else { "" };
        let asked = path_or_name.clone();
        self.run(
            "Opening note",
            cx,
            move |b| {
                let answer = b.get(&format!(
                    "/v1/repos/{}/note?path={}{view}",
                    repo.id,
                    encode(&path_or_name)
                ));
                // A note that is not there says something about the list
                // that offered it, which `run` cannot look into.
                match answer {
                    Err(message) if status::is_no_such_note(&message) => Ok(Err(message)),
                    other => other.map(Ok),
                }
            },
            move |this, content, cx| {
                let content = match content {
                    Ok(content) => content,
                    Err(message) => return this.note_not_found(&asked, message, cx),
                };
                // A picture that does not pass the library's check is not
                // drawn; the note reads without it.
                let figures: Vec<(String, openui_lang::Node)> = content["pictures"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|picture| {
                        let source = picture["source"].as_str()?;
                        if !cl_illustrate::review(source).is_empty() {
                            return None;
                        }
                        let root = cl_illustrate::check(source).root?;
                        Some((picture["section"].as_str()?.to_string(), root))
                    })
                    .collect();
                let info = &content["info"];
                let page = Page::Note {
                    path: info["path"].as_str().unwrap_or("").to_string(),
                    text: content["text"].as_str().unwrap_or("").to_string(),
                    sources: info["sources"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|s| s.as_str().map(str::to_string))
                        .collect(),
                    state: info["state"].as_str().unwrap_or("").to_string(),
                    figures,
                    explanation: info["explanation"].as_str().unwrap_or("").to_string(),
                    explained_by: info["explained_by"].as_str().unwrap_or("").to_string(),
                    behind: info["behind"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|reason| reason.as_str().map(str::to_string))
                        .collect(),
                    agent,
                    left_out: content["left_out"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|heading| heading.as_str().map(str::to_string))
                        .collect(),
                };
                match place {
                    Place::Here { remember } => this.set_page(page, remember),
                    Place::NewTab => this.show_in_new_tab(page, cx),
                }
            },
        );
    }

    /// Say that the note `asked` for is not in the wiki, as `run` says an
    /// error. When the app's own list offered it, the list is read again,
    /// so that the sidebar and the palette stop offering it, and the reason
    /// is judged (`status::missing`). A list that was out of date while the
    /// backend had counted no change is an error, and so a report: every
    /// way the notes change is meant to move that count.
    fn note_not_found(&mut self, asked: &str, message: String, cx: &mut Context<Self>) {
        log::warn!("Opening note: {message}");
        self.error = Some(message);
        // Or the next note the user opens would open in the editor.
        self.pending_edit = None;
        // A name typed or linked says nothing about the list.
        if !self.notes.iter().any(|note| note.path == asked) {
            return;
        }
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let asked = asked.to_string();
        let id = repo.id.clone();
        let list_rev = self.list_rev;
        let rev = self.backend_status.notes_rev;
        self.settings_request(
            cx,
            move |b| {
                let notes = load_list(b, &repo.id)?;
                // After the list: a change that the list shows is counted.
                let now = b
                    .status()?
                    .and_then(|body| status::parse(&body).notes_rev);
                Ok((notes, now))
            },
            move |this, result, cx| {
                let (notes, now) = match result {
                    Ok(read) => read,
                    Err(error) => {
                        log::warn!("could not read the note list again: {error}");
                        return;
                    }
                };
                // Unless another repository was opened meanwhile.
                if this.repo.as_ref().is_none_or(|open| open.id != id) {
                    return;
                }
                let listed = notes.notes.iter().any(|note| note.path == asked);
                // The count the app knew before it asked, not `now`: a
                // change after the list was read is in `now` and not in the
                // list.
                this.take_read_list(notes, rev, cx);
                match status::missing(listed, list_rev, now) {
                    status::Missing::FileGone => {
                        log::info!("the wiki lists a note whose file is gone; a sync puts it right");
                    }
                    status::Missing::BeforeThePoll => {}
                    // The text names no note, so that every such report is
                    // one issue; the line above it in the log names it.
                    status::Missing::Unannounced => log::error!(
                        "the note list was out of date and the backend had not said the wiki changed"
                    ),
                }
            },
        );
    }

    pub(crate) fn open_symbol(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading symbol",
            cx,
            move |b| {
                b.get(&format!(
                    "/v1/repos/{}/symbol?name={}",
                    repo.id,
                    encode(&name)
                ))
            },
            |this, detail, _| {
                let title = detail["symbol"]["name"]
                    .as_str()
                    .unwrap_or("Symbol")
                    .to_string();
                this.set_page(
                    Page::Generated {
                        title,
                        doc: Rc::new(live::symbol_page(&detail)),
                    },
                    true,
                );
            },
        );
    }

    /// Apply a theme and remember it. An open theme menu stays open, so that
    /// several can be tried in a row.
    pub(crate) fn select_theme(&mut self, name: &str, cx: &mut Context<Self>) {
        themes::select(name, cx);
        cx.notify();
    }

    /// Live page for a source file: risk, ownership, blast radius, symbols.
    pub(crate) fn open_file(&mut self, path: String, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let title = path.rsplit('/').next().unwrap_or(&path).to_string();
        self.run(
            "Loading file",
            cx,
            move |b| {
                let base = format!("/v1/repos/{}", repo.id);
                let target = encode(&path);
                Ok((
                    b.get(&format!("{base}/context?target={target}"))?,
                    b.get(&format!("{base}/risk?path={target}"))?,
                    b.get(&format!("{base}/blast-radius?path={target}"))?,
                ))
            },
            move |this, (context, risk, radius), _| {
                this.set_page(
                    Page::Generated {
                        title,
                        doc: Rc::new(live::file_page(&context, &risk, &radius)),
                    },
                    true,
                );
            },
        );
    }

    pub(crate) fn open_hotspots(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            "Loading hotspots",
            cx,
            move |b| b.get(&format!("/v1/repos/{}/hotspots?limit=40", repo.id)),
            |this, rows, _| {
                this.set_page(
                    Page::Generated {
                        title: "Hotspots".into(),
                        doc: Rc::new(live::hotspots_page(&rows)),
                    },
                    true,
                );
            },
        );
    }

    pub(crate) fn sync(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        self.run(
            SYNCING,
            cx,
            move |b| b.post(&format!("/v1/repos/{}/update", repo.id), &json!({})),
            |this, report, cx| {
                this.set_page(
                    Page::Generated {
                        title: "Sync".into(),
                        doc: Rc::new(live::sync_page(&report)),
                    },
                    true,
                );
                this.refresh(Landing::Stay, cx);
            },
        );
        // What the sync proposes is the app's own doing, not news.
        self.review.own_work = true;
    }

    /// Follow a link clicked in a note.
    pub(crate) fn follow_link(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(target) = url.strip_prefix(NOTE_SCHEME) {
            let new_tab = window.modifiers().control;
            self.run_action_with(&Action::Note(markdown::decode(target)), new_tab, cx);
        } else if url.starts_with("https://") || url.starts_with("http://") {
            cx.open_url(url);
        }
    }

    /// Do what a link, row or button of a generated page asks for.
    pub(crate) fn run_action(&mut self, action: &Action, cx: &mut Context<Self>) {
        self.run_action_with(action, false, cx);
    }

    /// Do what a link, row or button asks for; a note or a feature goes to a
    /// tab of its own when `new_tab`, as on a Ctrl+click.
    pub(crate) fn run_action_with(
        &mut self,
        action: &Action,
        new_tab: bool,
        cx: &mut Context<Self>,
    ) {
        match action {
            Action::Note(target) => self.open_note_for_user(target.clone(), new_tab, cx),
            Action::Feature(name) => self.open_feature(name, new_tab, cx),
            Action::Symbol(qualified) => self.open_symbol(qualified.clone(), cx),
            Action::File(path) => self.open_file(path.clone(), cx),
            Action::Motion(pref) => {
                motion::set(*pref, cx);
                cx.notify();
            }
            Action::Zoom(percent) => zoom::set(*percent, cx),
            Action::Reconnect => self.reconnect(cx),
            Action::OpenFolder => self.open_folder(cx),
            Action::CheckUpdates => self.check_for_update(cx),
            Action::InstallUpdate => self.install_update(cx),
            Action::AutoUpdate(on) => {
                update::set_auto_check(*on);
                cx.notify();
            }
            Action::Autostart(on) => {
                match autostart::set(*on) {
                    Ok(()) => log::info!("start with Windows: {}", if *on { "on" } else { "off" }),
                    Err(e) => {
                        log::warn!("start with Windows: {e}");
                        self.error = Some(e);
                    }
                }
                // The page reads the setting back from where Windows keeps
                // it, each time it is drawn.
                cx.notify();
            }
            Action::OpenLast(on) => {
                startup::set_open_last(*on);
                log::info!(
                    "open the last repository at start: {}",
                    if *on { "on" } else { "off" }
                );
                cx.notify();
            }
            Action::RememberFolders(on) => {
                sidebar_tree::set_remember(*on);
                log::info!(
                    "remember the sidebar's folders: {}",
                    if *on { "on" } else { "off" }
                );
                // From now on: what is open now is what the next start shows.
                if *on {
                    self.save_folders();
                }
                cx.notify();
            }
            Action::Backdrop(on) => {
                backdrop::set_shown(*on, cx);
                log::info!("background graph: {}", if *on { "on" } else { "off" });
                cx.notify();
            }
            Action::TabsOn(on) => {
                tab_prefs::set_tabs(*on, cx);
                log::info!("tabs: {}", if *on { "on" } else { "off" });
                // One view is left: the tab that shows.
                if !*on {
                    self.close_tabs(tab_ops::Close::Others(self.active_tab), cx);
                }
                cx.notify();
            }
            Action::NotesInNewTab(on) => {
                tab_prefs::set_new_tab(*on, cx);
                log::info!(
                    "open notes in a new tab: {}",
                    if *on { "on" } else { "off" }
                );
                cx.notify();
            }
            Action::ErrorReports(on) => {
                match cl_telemetry::set_consent(*on) {
                    Ok(()) => log::info!("send error reports: {}", if *on { "on" } else { "off" }),
                    Err(e) => {
                        log::warn!("could not keep the choice of error reports: {e}");
                        self.error = Some(format!("Could not save the choice: {e}"));
                    }
                }
                cx.notify();
            }
            Action::OpenRepo(id) => self.open_repo(id, cx),
            Action::ForgetRepo(id) => self.forget_repo(id.clone(), cx),
            Action::Sync => self.sync(cx),
            Action::OpenReview(id) => self.open_review_of(id, cx),
            Action::OpenLogs => self.open_logs(cx),
            // The rest belong to the Settings page.
            other => {
                self.run_settings_action(other, cx);
            }
        }
    }

    /// Show the folder of the log files in Explorer, so that a user can
    /// attach `app.log` and `backend.log` to a bug report.
    pub(crate) fn open_logs(&self, cx: &mut Context<Self>) {
        let dir = cl_core::logs::dir();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            log::warn!("could not create the logs folder {}: {e}", dir.display());
        }
        log::info!("opening the logs folder {}", dir.display());
        cx.open_with_system(&dir);
    }
}
