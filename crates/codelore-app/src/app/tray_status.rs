use crate::*;

impl AppView {
    /// Put the app's icon in the notification area. Without one (Windows
    /// refused, or the window has no name to hide it by) the app is as it
    /// was before: closing the window ends it.
    pub(crate) fn start_tray(&mut self, to_app: async_channel::Sender<Event>, window: &Window) {
        if win32::hwnd(window).is_none() {
            log::warn!("no tray icon: the window cannot be hidden");
            return;
        }
        let (touch, show, menu) = (to_app.clone(), to_app.clone(), to_app.clone());
        let made = tray::Tray::new(
            &self.tray_snapshot(),
            win32::small_icon_size(),
            move || _ = touch.try_send(Event::TrayTouched),
            move || _ = show.try_send(Event::Show),
            move |command| _ = menu.try_send(Event::Menu(command)),
        );
        match made {
            Ok(tray) => self.tray = Some(tray),
            Err(e) => {
                log::warn!("no tray icon ({e}): closing the window ends the app");
                // Started for the tray, the app would be running with nothing
                // of it on screen and no way to reach it.
                if startup::launch().tray {
                    _ = to_app.try_send(Event::Show);
                }
            }
        }
    }

    /// What the tray shows of the app right now.
    pub(crate) fn tray_snapshot(&self) -> tray::Snapshot {
        let current = self.repo.as_ref().map(|repo| repo.id.as_str());
        // Another repository is named, as the user knows it; the open one is
        // matched by its id.
        let updating: Vec<String> = self
            .backend_status
            .updating
            .iter()
            .map(|id| {
                self.repos
                    .iter()
                    .find(|repo| &repo.id == id && Some(id.as_str()) != current)
                    .map_or_else(|| id.clone(), |repo| repo.name.clone())
            })
            .collect();
        let connected = self.backend.is_some() && !self.backend_silent;
        let state = if self.connection.backend_busy() && self.busy.is_none() {
            status::BACKEND_BUSY.to_string()
        } else {
            status::state_text(connected, self.busy.as_deref(), &updating, current)
        };
        let state = status::state_with_calls(state, self.backend_status.waiting_calls);
        tray::Snapshot {
            repo: self.repo.as_ref().map(|repo| repo.name.clone()),
            state: status::state_with_job(state, self.backend_status.model_job.as_deref()),
            mcp: status::mcp_text(self.backend_status.bridge),
            can_sync: connected
                && self.repo.is_some()
                && self.busy.is_none()
                && updating.is_empty()
                && !self.update.installing(),
            recent: self.recent.clone(),
            update: self
                .update
                .available()
                .map(|release| release.version.to_string()),
        }
    }

    pub(crate) fn refresh_tray(&mut self) {
        if self.tray.is_some() {
            let snapshot = self.tray_snapshot();
            if let Some(tray) = &mut self.tray {
                tray.refresh(&snapshot);
            }
        }
    }

    /// Ask the backend every few seconds what it is doing, for as long as
    /// the app runs: the tray icon says it, also while the window is hidden.
    /// The same loop tries to reach a backend that was lost, or never
    /// reached, again (`supervise`).
    pub(crate) fn start_status_poll(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            loop {
                // Not while an update is installed: it stops the backend.
                let Ok(backend) = this.update(cx, |this, _| {
                    // A count that rises while the app syncs is its own doing.
                    this.review.asked_during_own_work =
                        review::own_work(this.review.own_work, this.busy.as_deref());
                    this.backend.clone().filter(|_| !this.update.installing())
                }) else {
                    return;
                };
                let answer = match backend {
                    Some(backend) => {
                        Some(executor.spawn(async move { backend.poll_status() }).await)
                    }
                    None => None,
                };
                let pause = match &answer {
                    Some(Ok(None)) => OLD_BACKEND_PAUSE,
                    _ => STATUS_PAUSE,
                };
                let Ok((due, pause)) = this.update(cx, |this, cx| {
                    this.take_status(answer, cx);
                    // A busy backend is asked less often.
                    (this.supervise(cx), this.connection.poll_pause(pause))
                }) else {
                    return;
                };
                executor
                    .timer(due.map_or(pause, |due| due.min(pause)))
                    .await;
            }
        })
        .detach();
    }

    /// Keep what the backend answered to `GET /v1/status`; `None` when it
    /// was not asked. The window shows none of it, so nothing is redrawn,
    /// unless the backend has just been lost (a banner then says so), and
    /// except the note list and the waiting notes: they are read again when
    /// the backend says a vault or an agent's hold on a note changed,
    /// whoever changed it. New proposals are told by a notice
    /// (`take_proposal_counts`). The backdrop also hears whether a wiki is
    /// being written.
    pub(crate) fn take_status(
        &mut self,
        answer: Option<Result<Option<Value>, cl_client::Unanswered>>,
        cx: &mut Context<Self>,
    ) {
        let was_busy = self.connection.backend_busy();
        let poll = match &answer {
            Some(Ok(_)) => connection::Poll::Answered,
            Some(Err(unanswered)) if unanswered.busy => connection::Poll::Busy,
            Some(Err(_)) => connection::Poll::Silent,
            None => connection::Poll::NotAsked,
        };
        let remote = self.backend.as_ref().is_some_and(Backend::is_remote);
        if self
            .connection
            .polled(poll, remote, std::time::Instant::now())
        {
            log::warn!("the backend stopped answering; trying to reach it again");
            cx.notify();
        } else if was_busy != self.connection.backend_busy() {
            if was_busy {
                log::info!("the backend answers again");
            } else {
                log::info!("the backend is busy; waiting for it to answer");
            }
            cx.notify();
        }
        match answer {
            Some(Ok(Some(body))) => {
                let status = status::parse(&body);
                self.take_proposal_counts(status.proposals.clone(), status.pending.clone(), cx);
                self.backend_status = status;
                self.backend_silent = false;
            }
            Some(Ok(None)) => {
                self.take_proposal_counts(None, None, cx);
                self.backend_status = status::Backend {
                    updating: Vec::new(),
                    bridge: status::Bridge::OldBackend,
                    model_job: None,
                    proposals: None,
                    pending: None,
                    notes_rev: None,
                    waiting_calls: 0,
                };
                self.backend_silent = false;
            }
            Some(Err(e)) => {
                if !self.backend_silent {
                    log::info!("the backend did not say what it is doing: {}", e.message);
                }
                self.backend_status = status::Backend::default();
                self.backend_silent = true;
            }
            None => {
                self.take_proposal_counts(None, None, cx);
                self.backend_status = status::Backend::default();
                self.backend_silent = false;
            }
        }
        self.take_notes_rev(cx);
        self.refresh_tray();
        self.tell_backdrop(cx);
    }

    /// The backend answered a request that is not a status poll. A backend
    /// that was busy is then busy no more: the banner goes now, and does not
    /// wait for the next poll, which the busy back-off may have put off by
    /// half a minute.
    pub(crate) fn backend_answered(&mut self, cx: &mut Context<Self>) {
        if self.connection.answered() {
            log::info!("the backend answers again");
            self.refresh_tray();
            cx.notify();
        }
    }

    /// Read the note list and the waiting notes again when the backend's
    /// `notes_rev` says a vault changed since they were read. Not while the
    /// app is idle (`efficiency`): only the window shows them, and the app
    /// catches up when it wakes. A backend that does not count, or did not
    /// answer, changes nothing: what `refresh` read stays.
    pub(crate) fn take_notes_rev(&mut self, cx: &mut Context<Self>) {
        if efficiency::is_idle(cx) {
            return;
        }
        if let Some(rev) = self.backend_status.notes_rev
            && self.rev_seen != Some(rev)
        {
            self.rev_seen = Some(rev);
            self.load_waiting(cx);
            self.reload_note_list(cx);
        }
    }

    /// Tell the backdrop whether a wiki is being written: by this app's
    /// sync, or by an update the backend runs for anybody, an agent's
    /// included, as the last answer to `GET /v1/status` said.
    pub(crate) fn tell_backdrop(&self, cx: &mut App) {
        let writing =
            self.busy.as_deref() == Some(SYNCING) || !self.backend_status.updating.is_empty();
        backdrop::set_writing(writing, cx);
    }

    /// Read the open repository's notes that wait for a coding agent, for
    /// the toolbar's count and the Waiting notes page. The lookup is quiet,
    /// as the search suggestions are: it sets no busy line and no error, and
    /// a failed one keeps what was read before.
    pub(crate) fn load_waiting(&mut self, cx: &mut Context<Self>) {
        let (Some(repo), Some(backend)) = (self.repo.clone(), self.backend.clone()) else {
            return;
        };
        if self.update.installing() {
            return;
        }
        let id = repo.id;
        self.waiting_task = Some(cx.spawn(async move |this, cx| {
            let path = format!("/v1/repos/{id}/explanations?all=true");
            let answer = cx
                .background_executor()
                .spawn(async move { backend.get(&path) })
                .await;
            _ = this.update(cx, |this, cx| {
                // Another repository was opened meanwhile.
                if this.repo.as_ref().map(|repo| repo.id.as_str()) != Some(id.as_str()) {
                    return;
                }
                match answer {
                    Ok(queue) => {
                        this.backend_answered(cx);
                        this.waiting = Some(queue);
                        cx.notify();
                    }
                    Err(message) => log::debug!("the waiting notes were not read: {message}"),
                }
            });
        }));
    }

    /// Forget the waiting notes of the repository that is left, so that
    /// none of them show for the next one until its own are read.
    pub(crate) fn forget_waiting(&mut self) {
        self.waiting = None;
        self.rev_seen = None;
        self.waiting_task = None;
    }

    /// Show the notes that wait for a coding agent, and read them again.
    pub(crate) fn open_waiting(&mut self, cx: &mut Context<Self>) {
        if self.repo.is_none() {
            return;
        }
        if matches!(self.page, Page::Waiting) {
            // `show_page` reads the switch when the page opens; it may have
            // changed since.
            self.auto_explain = read_auto_explain();
        } else {
            self.set_page(Page::Waiting, true);
        }
        self.load_waiting(cx);
        cx.notify();
    }
}
