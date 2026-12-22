use crate::*;

impl AppView {
    /// At start: undo an update that did not finish or clear what a finished
    /// one left, then look for a new release if the daily check is due. Only
    /// an installed copy does either.
    pub(crate) fn start_updates(&mut self, cx: &mut Context<Self>) {
        let Some(install) = cl_update::installed_dir() else {
            return;
        };
        let check = update::auto_check() && update::due();
        self.update = if check {
            update::State::Checking
        } else {
            update::State::Idle
        };
        cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            let found = executor
                .spawn({
                    let install = install.clone();
                    async move {
                        for line in cl_update::recover_and_clean(&install) {
                            log::info!("update: {line}");
                        }
                        // An installation updated from CodeWiki still has
                        // its Run value, Start Menu shortcut and Apps entry
                        // under that name: moved once, after the recovery,
                        // which may undo the swap that brought this app.
                        crate::legacy_entries::migrate_installed(&install);
                        check.then(update::check)
                    }
                })
                .await;
            if let Some(found) = found {
                _ = this.update(cx, |this, cx| this.show_check(found, cx));
            }
            // Right after an update, the app this one replaced is still
            // ending, and Windows does not delete a program that runs. Clean
            // up once more when it has had time to go.
            for _ in 0..CLEANUP_RETRIES {
                if cl_update::leftovers(&install).is_empty() {
                    break;
                }
                executor.timer(CLEANUP_PAUSE).await;
                let install = install.clone();
                executor
                    .spawn(async move {
                        for line in cl_update::recover_and_clean(&install) {
                            log::info!("update: {line}");
                        }
                    })
                    .await;
            }
            // The app stays in the tray, for weeks perhaps: look again
            // whenever the daily check is due. It only ever offers.
            loop {
                executor.timer(RECHECK_PAUSE).await;
                let Ok(due) = this.update(cx, |this, _| {
                    this.update.can_check() && update::auto_check() && update::due()
                }) else {
                    return;
                };
                if !due {
                    continue;
                }
                let found = executor.spawn(async { update::check() }).await;
                if this
                    .update(cx, |this, cx| this.show_check(found, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// Look for a newer release now.
    pub(crate) fn check_for_update(&mut self, cx: &mut Context<Self>) {
        if !self.update.can_check() {
            return;
        }
        self.update = update::State::Checking;
        self.refresh_settings(cx);
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async { update::check() })
                .await;
            _ = this.update(cx, |this, cx| this.show_check(found, cx));
        })
        .detach();
    }

    pub(crate) fn show_check(&mut self, found: cl_update::Check, cx: &mut Context<Self>) {
        match &found {
            cl_update::Check::Newer(release) => {
                log::info!("update: {} is available", release.version);
            }
            cl_update::Check::UpToDate => log::info!("update: this is the latest version"),
            cl_update::Check::Unavailable(why) => log::warn!("update: could not check: {why}"),
        }
        self.update = update::State::from_check(found);
        self.refresh_settings(cx);
    }

    /// Show what changed on the settings page, when it is open. The page is
    /// built from the app's state on every frame, so a new frame is all it
    /// takes.
    pub(crate) fn refresh_settings(&mut self, cx: &mut Context<Self>) {
        cx.notify();
    }

    /// Download the release the last check found, put it in place of this
    /// installation and restart. The backend is stopped first: it would keep
    /// serving the old code.
    pub(crate) fn install_update(&mut self, cx: &mut Context<Self>) {
        let Some(release) = self.update.available().cloned() else {
            return;
        };
        if let Some(busy) = &self.busy {
            self.error = Some(format!(
                "Wait for “{busy}” to finish, then install the update."
            ));
            cx.notify();
            return;
        }
        // A restart would lose unsaved edits.
        if !self.can_leave() {
            cx.notify();
            return;
        }
        let Some(install) = cl_update::installed_dir() else {
            return;
        };
        let version = release.version.clone();
        log::info!("update: installing {version} into {}", install.display());
        self.update = update::State::Installing(version.clone());
        // An attempt to reach the backend that is under way must not start
        // one from the programs about to be replaced.
        cl_client::hold_starts(true);
        self.busy = Some(format!("Updating to {version}"));
        self.error = None;
        self.refresh_settings(cx);
        // A backend named by CODELORE_URL runs elsewhere; it is not ours.
        let backend = self.backend.clone().filter(|_| !cl_client::uses_remote());
        // The new app opens the same repository; without one, the one used
        // last.
        let args: Vec<std::ffi::OsString> = self
            .repo
            .as_ref()
            .map(|repo| repo.path.clone())
            .filter(|path| std::path::Path::new(path).is_dir())
            .map(Into::into)
            .into_iter()
            .collect();
        cx.spawn(async move |this, cx| {
            let (outcome, backend_answers) = cx
                .background_executor()
                .spawn(async move {
                    let installed = cl_update::install(&install, &release, || match &backend {
                        Some(backend) if !backend.stop() => Err(
                            "CodeLore's backend is still busy with other work; try again when it finishes"
                                .to_string(),
                        ),
                        _ => Ok(()),
                    });
                    let outcome = match installed {
                        Ok(how) => {
                            log::info!("update: {how:?}; restarting");
                            // The new app must become the running one, not
                            // hand over to this one, which is about to end.
                            instance::release();
                            match cl_update::relaunch(&install, &args) {
                                Ok(()) => Ok(true),
                                Err(e) => {
                                    log::error!("update: {e}");
                                    Ok(false)
                                }
                            }
                        }
                        Err(e) => {
                            log::warn!("update: {e}");
                            Err((release, e))
                        }
                    };
                    // A backend that was not ours to stop is still there.
                    let answers = backend.as_ref().is_none_or(Backend::answers);
                    (outcome, answers)
                })
                .await;
            _ = this.update(cx, |this, cx| {
                this.busy = None;
                if !backend_answers {
                    this.backend = None;
                }
                match outcome {
                    Ok(true) => {
                        cx.quit();
                        return;
                    }
                    Ok(false) => {
                        this.update = update::State::Installed(version.clone());
                        this.error = Some(format!(
                            "CodeLore {version} is installed, but it could not restart itself. Close CodeLore and open it again."
                        ));
                    }
                    Err((release, e)) => {
                        this.update = update::State::Available(release);
                        this.error = Some(format!("The update to {version} failed: {e}."));
                        cl_client::hold_starts(false);
                        // The swap failed after the backend was stopped. The
                        // old programs are back in place: start it again.
                        if this.backend.is_none() {
                            this.restart_backend(cx);
                        }
                    }
                }
                this.refresh_settings(cx);
            });
        })
            .detach();
    }

    /// Find or start a backend again without leaving the page or clearing
    /// the message shown. On failure the backend counts as lost: the banner
    /// shows, and the app keeps trying.
    pub(crate) fn restart_backend(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { Backend::connect() })
                .await;
            _ = this.update(cx, |this, cx| {
                match result {
                    Ok(backend) => this.backend = Some(backend),
                    Err(message) => {
                        log::warn!("the backend did not start again: {message}");
                        this.connection
                            .lose(cl_client::uses_remote(), std::time::Instant::now());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
