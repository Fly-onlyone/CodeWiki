use crate::*;

/// The work [`AppView::run`] has under way, and the pages asked for meanwhile.
/// A backend that is held answers late and all at once: the result of an
/// older run must not take the place of a page asked for after it.
#[derive(Debug, Default)]
pub(crate) struct Runs {
    /// The id the next run gets.
    next: u64,
    /// The runs not finished, oldest first: id, label, and [`Runs::asks`]
    /// as it started.
    running: Vec<(u64, String, u64)>,
    /// How many pages were asked for: one for each run started and for each
    /// page shown.
    asks: u64,
    /// Set while the result of a run that may not change the page is
    /// applied: [`AppView::set_page`] then keeps the page.
    pub(crate) hold_page: bool,
    /// A page change was kept back while [`Runs::hold_page`] was set.
    pub(crate) page_kept: bool,
}

impl Runs {
    /// A run labelled `label` starts; its id.
    pub(crate) fn start(&mut self, label: &str) -> u64 {
        self.next += 1;
        self.asks += 1;
        self.running.push((self.next, label.to_string(), self.asks));
        self.next
    }

    /// A page was shown, by the user or by a run.
    pub(crate) fn asked(&mut self) {
        self.asks += 1;
    }

    /// Run `id` finished: whether it may change the page (no page was asked
    /// for after it started), and the label of the newest run still under
    /// way, for the busy line.
    pub(crate) fn finish(&mut self, id: u64) -> (bool, Option<String>) {
        let navigates = self
            .running
            .iter()
            .find(|(run, ..)| *run == id)
            .is_some_and(|(.., asks)| *asks == self.asks);
        self.running.retain(|(run, ..)| *run != id);
        let newest = self.running.last().map(|(_, label, _)| label.clone());
        (navigates, newest)
    }
}

impl AppView {
    /// Run blocking backend work off the UI thread, then apply the result.
    /// Nothing starts while an update is installed: it stops the backend.
    /// The busy line shows the newest run under way. A run whose result
    /// comes after another page was asked for applies it without changing
    /// the page, and tells the user in a toast (`Runs`).
    pub(crate) fn run<T: Send + 'static>(
        &mut self,
        label: &str,
        cx: &mut Context<Self>,
        work: impl FnOnce(&Backend) -> Result<T, String> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        if self.update.installing() {
            return;
        }
        let Some(backend) = self.backend.clone() else {
            return;
        };
        let id = self.runs.start(label);
        self.busy = Some(label.to_string());
        // The app's sync and the loading of the open repository mark
        // themselves as its own work after this (`review::own_work`);
        // nothing else is.
        self.review.own_work = false;
        self.error = None;
        self.tell_backdrop(cx);
        cx.notify();
        let label = label.to_string();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { work(&backend) })
                .await;
            _ = this.update(cx, |this, cx| {
                let (navigates, newest) = this.runs.finish(id);
                this.busy = newest;
                this.tell_backdrop(cx);
                if result.is_ok() {
                    this.backend_answered(cx);
                }
                match result {
                    Ok(value) if navigates => done(this, value, cx),
                    Ok(value) => {
                        this.runs.hold_page = true;
                        done(this, value, cx);
                        this.runs.hold_page = false;
                        if std::mem::take(&mut this.runs.page_kept) {
                            this.tell_run_result(&label, None, cx);
                        }
                    }
                    Err(message) => {
                        log::warn!("{label}: {message}");
                        if navigates {
                            this.error = Some(message);
                        } else {
                            this.tell_run_result(&label, Some(message), cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Tell the user how run `label` ended, `error` or done, when its
    /// result came after another page was asked for and stays off screen.
    fn tell_run_result(&mut self, label: &str, error: Option<String>, cx: &mut Context<Self>) {
        let (tone, title) = match &error {
            Some(_) => (Tone::Error, format!("{label} failed")),
            None => (Tone::Success, format!("{label}: done")),
        };
        self.notify_user(
            toasts::Notice {
                key: format!("run {label}"),
                tone,
                topic: toasts::Topic::Backend,
                title,
                body: error,
                action: None,
                throttle: false,
            },
            cx,
        );
    }

    pub(crate) fn connect(&mut self, cx: &mut Context<Self>) {
        let seq = self.connection.seq();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { reach(connection::Attempt::Full, true, None) })
                .await;
            _ = this.update(cx, |this, cx| {
                // The user chose another backend since: its connect decides.
                if !this.connection.is_current(seq) {
                    return;
                }
                this.busy = None;
                match result {
                    Ok(reached) => this.take_connection(reached, cx),
                    Err(message) => {
                        log::error!("the backend is not reachable: {message}");
                        let log = cl_core::logs::path("backend").display().to_string();
                        let logs = cl_core::logs::dir().display().to_string();
                        // The backend saved in the settings, when it is the
                        // one that was tried: the variable wins over it.
                        let remote = cl_client::saved_remote()
                            .filter(|remote| remote.in_use && cl_client::env_remote().is_none())
                            .map(|remote| remote.url);
                        this.set_page(
                            Page::Notice(Rc::new(live::offline_page(
                                &log,
                                &logs,
                                remote.as_deref(),
                            ))),
                            false,
                        );
                        // The page says the app keeps trying.
                        this.connection.offline(std::time::Instant::now());
                        // After the page change, which clears the error.
                        this.error = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Use a backend reached at start, or after the user chose another: open
    /// the folder the app was started on, else the repository opened last,
    /// else Home; then what a second launch asked for meanwhile.
    pub(crate) fn take_connection(&mut self, reached: Reached, cx: &mut Context<Self>) {
        let (backend, repos, missing, opened) = reached;
        self.backend = Some(backend);
        self.take_repos(repos, missing);
        let first = opened
            .and_then(|id| self.repos.iter().find(|r| r.id == id).cloned())
            .or_else(|| self.newest_recent());
        match first {
            Some(repo) => self.select_repo(repo, Landing::Startup, cx),
            None => self.set_page(Page::Home, false),
        }
        if let Some(request) = self.pending_request.take() {
            self.open_request(request, cx);
        }
    }

    /// Make the attempt to reach the backend again that is due, if one is,
    /// in a task of its own: a start may take half a minute, and the status
    /// polls go on meanwhile. Returns how long until the next is due.
    pub(crate) fn supervise(&mut self, cx: &mut Context<Self>) -> Option<std::time::Duration> {
        // Not while an update is installed: it stops the backend.
        if self.update.installing() {
            return None;
        }
        let now = std::time::Instant::now();
        if let Some((attempt, seq)) = self.connection.due(now) {
            // Reached from the offline page, the backend is used as at start.
            let startup = self.connection.lost() == Some(connection::Lost::Startup);
            log::debug!("trying to reach the backend again: {attempt:?}");
            // A replace stops the backend in use, which hung, first.
            let current = self.backend.clone();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { reach(attempt, startup, current) })
                    .await;
                _ = this.update(cx, |this, cx| this.take_attempt(seq, result, cx));
            })
            .detach();
        }
        self.connection.until_due(now)
    }

    /// Take what attempt `seq` to reach the backend again found. A result
    /// the user overtook, by choosing another backend or pressing "Try
    /// again", is dropped. So is one that arrives while an update is
    /// installed, which stops the backend: it counts as failed, and the
    /// attempts go on if the update fails.
    pub(crate) fn take_attempt(
        &mut self,
        seq: u64,
        result: Result<Reached, String>,
        cx: &mut Context<Self>,
    ) {
        let reached = match result {
            Ok(_) if self.update.installing() => {
                self.connection.failed(seq, std::time::Instant::now());
                return;
            }
            Ok(reached) => reached,
            Err(message) => {
                if self.connection.failed(seq, std::time::Instant::now()) {
                    log::debug!("the backend is still not reachable: {message}");
                }
                return;
            }
        };
        let Some(lost) = self.connection.succeeded(seq) else {
            return;
        };
        log::info!("reached the backend at {}", reached.0.url());
        let title = match lost {
            connection::Lost::Startup => {
                self.error = None;
                if self.on_settings_page() {
                    // The user went from the offline page to the settings,
                    // maybe to type another backend's address: they stay,
                    // and what the page shows loads behind them.
                    let (backend, repos, missing, _) = reached;
                    self.backend = Some(backend);
                    self.take_repos(repos, missing);
                    self.reload_settings(cx);
                    // What a second launch asked for meanwhile is carried
                    // out, as it would be from the settings when connected.
                    if let Some(request) = self.pending_request.take() {
                        self.open_request(request, cx);
                    }
                } else {
                    self.take_connection(reached, cx);
                }
                "Connected"
            }
            connection::Lost::MidSession => {
                let (backend, repos, missing, _) = reached;
                self.retire_replaced(&backend, cx);
                self.backend = Some(backend);
                self.backend_silent = false;
                // An action that failed while the backend was away left its
                // error; the reason is gone.
                self.error = None;
                self.review.load_error = None;
                self.take_repos(repos, missing);
                self.reload_repo(cx);
                // What the settings show was read before the loss, and a
                // request that failed meanwhile ended the embedding retry.
                if self.on_settings_page() {
                    self.reload_settings(cx);
                }
                "Reconnected"
            }
        };
        self.notify_user(
            toasts::Notice {
                key: "backend".into(),
                tone: Tone::Success,
                topic: toasts::Topic::Backend,
                title: title.into(),
                body: None,
                action: None,
                throttle: false,
            },
            cx,
        );
        cx.notify();
    }

    /// Stop the backend in use when `next` takes its place: one that was
    /// lost and is not the backend reached again, as a backend that went
    /// silent and was started anew. Its process may still run; it is asked
    /// to stop, and ended after the stop timeout if this app started it.
    pub(crate) fn retire_replaced(&self, next: &Backend, cx: &mut Context<Self>) {
        let Some(old) = self.backend.clone().filter(|old| !old.is_same(next)) else {
            return;
        };
        if old.is_remote() {
            return;
        }
        log::info!("stopping the backend at {}, which was replaced", old.url());
        cx.background_executor()
            .spawn(async move {
                if !old.retire() {
                    log::warn!("the replaced backend at {} still runs", old.url());
                }
            })
            .detach();
    }

    /// Load the open repository's notes, proposals and waiting notes again
    /// once the backend is back: quietly, with no progress bar, and the page
    /// and any message kept. A repository the backend no longer has leaves
    /// for Home.
    pub(crate) fn reload_repo(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        if !self.repos.iter().any(|known| known.id == repo.id) {
            log::warn!("the backend no longer has the repository {}", repo.name);
            if self.can_leave() {
                self.close_repo();
                self.set_page(Page::Home, false);
            }
            return;
        }
        self.reload_notes(cx, |_, _| {});
        // A backend that started anew counts `notes_rev` from zero, which
        // may be the number last seen.
        self.load_waiting(cx);
    }

    /// Load the open repository's notes and proposals again, quietly, then
    /// do `then`: after the backend came back, after a decision on the
    /// review page, and when new proposals wait.
    pub(crate) fn reload_notes(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let id = repo.id.clone();
        let rev = self.backend_status.notes_rev;
        self.settings_request(
            cx,
            move |b| load_notes(b, &repo.id),
            move |this, result, cx| match result {
                // Unless another repository was opened meanwhile.
                Ok(_) if this.repo.as_ref().is_none_or(|open| open.id != id) => {}
                Ok((listed, proposals)) => {
                    this.take_notes(listed, &proposals, rev, cx);
                    then(this, cx);
                }
                Err(error) => log::warn!("could not load the notes again: {error}"),
            },
        );
    }

    /// Read the open repository's note list again, quietly, when the backend
    /// says the notes changed: a sync that someone else started (an agent
    /// through the MCP bridge, the command line) adds and removes notes, and
    /// the sidebar and the palette would go on offering what is gone. The
    /// proposals are not read: `take_proposal_counts` tells of new ones.
    pub(crate) fn reload_note_list(&mut self, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        // The first load is under way and brings the list as it is now.
        if !self.notes_loaded {
            return;
        }
        let id = repo.id.clone();
        let rev = self.backend_status.notes_rev;
        self.settings_request(
            cx,
            move |b| load_list(b, &repo.id),
            move |this, result, cx| match result {
                // Unless another repository was opened meanwhile.
                Ok(_) if this.repo.as_ref().is_none_or(|open| open.id != id) => {}
                Ok(listed) => {
                    // The line above the page that sent the user to a sync
                    // is answered by the sync that changed this list.
                    let changed = listed.notes != this.notes;
                    if status::answered_by_sync(this.error.as_deref(), changed) {
                        this.error = None;
                        cx.notify();
                    }
                    this.take_read_list(listed, rev, cx)
                }
                Err(error) => log::warn!("could not read the note list again: {error}"),
            },
        );
    }

    /// Keep a note list that was read again. The same notes change nothing
    /// that is drawn, which is the usual case: the backend counts every
    /// change, of a claim on a waiting note too.
    pub(crate) fn take_read_list(
        &mut self,
        listed: Listed,
        rev: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let Listed { notes, features } = listed;
        // A new list of features may leave every note as it was.
        let regrouped = self.take_features(features);
        if notes == self.notes && !regrouped {
            self.list_rev = rev;
            return;
        }
        log::info!(
            "the note list was read again: {} notes ({} before)",
            notes.len(),
            self.notes.len()
        );
        self.take_note_list(notes, rev, cx);
    }

    /// Forget the open repository, its notes, its tabs and the notes that
    /// wait for an agent.
    pub(crate) fn close_repo(&mut self) {
        self.repo = None;
        self.notes.clear();
        self.notes_loaded = false;
        self.features = None;
        self.list_rev = None;
        self.pending_proposals.clear();
        self.history.clear();
        self.tabs = vec![Tab::new(Page::Message(String::new()))];
        self.active_tab = 0;
        self.forget_waiting();
    }

    /// The line above the page while the backend in use does not answer and
    /// the app tries to reach it again.
    /// Also while it is busy: it runs, and the app waits for it.
    pub(crate) fn reconnect_banner(&self, cx: &App) -> Option<Div> {
        let text = if self.connection.lost() == Some(connection::Lost::MidSession) {
            "Backend not reachable, reconnecting…"
        } else if self.connection.backend_busy() {
            "Backend busy, waiting for it to answer…"
        } else {
            return None;
        };
        Some(div().p_2().child(feedback::alert(Tone::Warning, text, cx)))
    }

    /// Try the backend again after it could not be reached. Does nothing
    /// while connected or while another connect runs; what an automatic
    /// attempt under way finds is dropped.
    pub(crate) fn reconnect(&mut self, cx: &mut Context<Self>) {
        // Lost mid-session: an attempt now, which may start a backend on
        // this machine again; the page stays.
        if self.connection.retry_now(std::time::Instant::now()) {
            log::info!("reconnecting, as asked");
            self.supervise(cx);
            cx.notify();
            return;
        }
        if self.backend.is_some() || self.busy.is_some() {
            return;
        }
        // At once, and the waits of the automatic attempts start over.
        self.connection.restart();
        self.busy = Some("Connecting".into());
        self.error = None;
        self.set_page(Page::Message(String::new()), false);
        cx.notify();
        self.connect(cx);
    }
}
