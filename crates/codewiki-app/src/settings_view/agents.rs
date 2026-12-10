//! The agents' part of the settings: their switches, who decides proposals,
//! and the folders kept from them.

use super::*;

impl AppView {
    /// Do what a switch of the agents' settings asks for, or the start of a
    /// new list of folders kept from them. Returns false for any other
    /// action.
    pub(super) fn run_agent_settings_action(
        &mut self,
        action: &Action,
        cx: &mut Context<Self>,
    ) -> bool {
        match action {
            Action::AutoExplain(on) => {
                match auto_explain::save(&cw_core::paths::data_dir(), *on) {
                    Ok(()) => {
                        log::info!("auto explaining is now {}", if *on { "on" } else { "off" });
                        self.settings.auto_explain = *on;
                        self.auto_explain = on.then_some(self.settings.auto_explain_count);
                    }
                    Err(error) => {
                        log::warn!("auto explaining could not be saved: {error}");
                        self.settings.error =
                            Some("Could not save the auto explaining switch.".into());
                    }
                }
                cx.notify();
            }
            Action::AutoExplainCount(count) => {
                match auto_explain::save_count(&cw_core::paths::data_dir(), *count) {
                    Ok(()) => {
                        log::info!("auto explaining now explains {count:?} notes");
                        self.settings.auto_explain_count = *count;
                        if self.settings.auto_explain {
                            self.auto_explain = Some(*count);
                        }
                    }
                    Err(error) => {
                        log::warn!("the count of notes to explain could not be saved: {error}");
                        self.settings.error =
                            Some("Could not save how many notes to explain.".into());
                    }
                }
                cx.notify();
            }
            Action::ProposalReview(_) | Action::ProposalReviewConfirmed => {
                match settings_pages::review_step(
                    self.settings.proposal_review,
                    self.settings.review_danger_armed,
                    action,
                ) {
                    Some(ReviewStep::Arm) => self.settings.review_danger_armed = true,
                    Some(ReviewStep::Save(mode)) => match proposal_review::save(mode) {
                        Ok(()) => {
                            log::info!("proposals are now decided by: {}", mode.as_str());
                            self.settings.proposal_review = mode;
                            self.settings.disarm_review();
                        }
                        Err(error) => {
                            log::warn!("who decides proposals could not be saved: {error}");
                            self.settings.error =
                                Some("Could not save who decides proposals.".into());
                        }
                    },
                    None => {}
                }
                cx.notify();
            }
            Action::AgentsOpen(on) => {
                match agent_projects::save_open(&cw_core::paths::data_dir(), *on) {
                    Ok(()) => {
                        log::info!(
                            "agents may {} open new projects",
                            if *on { "now" } else { "no longer" }
                        );
                        self.settings.agents_open = *on;
                    }
                    Err(error) => {
                        log::warn!("the switch for opening projects could not be saved: {error}");
                        self.settings.error =
                            Some("Could not save the switch for opening projects.".into());
                    }
                }
                cx.notify();
            }
            Action::AgentsClose(on) => {
                match agent_projects::save_close(&cw_core::paths::data_dir(), *on) {
                    Ok(()) => {
                        log::info!(
                            "agents may {} close projects",
                            if *on { "now" } else { "no longer" }
                        );
                        self.settings.agents_close = *on;
                    }
                    Err(error) => {
                        log::warn!("the switch for closing projects could not be saved: {error}");
                        self.settings.error =
                            Some("Could not save the switch for closing projects.".into());
                    }
                }
                cx.notify();
            }
            Action::AgentsFacts(on) => {
                match agent_facts::save(&cw_core::paths::data_dir(), *on) {
                    Ok(()) => {
                        log::info!(
                            "agents {} get a file's wiki facts before an edit",
                            if *on { "now" } else { "no longer" }
                        );
                        self.settings.agents_facts = *on;
                    }
                    Err(error) => {
                        log::warn!("the switch for wiki facts could not be saved: {error}");
                        self.settings.error =
                            Some("Could not save the switch for wiki facts.".into());
                    }
                }
                cx.notify();
            }
            Action::ResetAgentsList => {
                match agents_off::reset(&cw_core::paths::data_dir()) {
                    Ok(()) => {
                        log::info!("started a new list of folders kept from coding agents");
                        self.reload_agents_off();
                        self.settings.agents_note = None;
                    }
                    Err(error) => self.fail_agents_change("start a new list", &error),
                }
                cx.notify();
            }
            _ => return false,
        }
        true
    }

    /// Read the auto explaining switch and its count again.
    pub(super) fn reload_auto_explain(&mut self) {
        let data = cw_core::paths::data_dir();
        self.settings.auto_explain = auto_explain::load(&data);
        self.settings.auto_explain_count = auto_explain::load_count(&data);
    }

    /// Read who decides proposals again: a file the backend reads too. A
    /// choice that waits for its confirmation is dropped.
    pub(super) fn reload_proposal_review(&mut self) {
        self.settings.proposal_review = proposal_review::load();
        self.settings.disarm_review();
    }

    /// Read the two switches for the project list again: files another
    /// program may change.
    pub(super) fn reload_agent_projects(&mut self) {
        let data = cw_core::paths::data_dir();
        self.settings.agents_open = agent_projects::open_allowed(&data);
        self.settings.agents_close = agent_projects::close_allowed(&data);
        self.settings.agents_facts = agent_facts::allowed(&data);
    }

    /// Read the list of folders kept from coding agents again.
    pub(super) fn reload_agents_off(&mut self) {
        self.refresh_agents_off();
        self.settings.agents_note = None;
    }

    /// Read the list again, and work out what it means for each project of
    /// Home and for the palette. All file access happens here, when the data
    /// is refreshed, never while a page is built.
    pub(crate) fn refresh_agents_off(&mut self) {
        self.settings.agents_off = read_agents_off();
        // An unreadable list passes as empty here; Settings shows the error.
        let entries: Vec<std::path::PathBuf> = match &self.settings.agents_off {
            Ok(folders) => folders.iter().map(|folder| folder.path.clone()).collect(),
            Err(_) => Vec::new(),
        };
        self.kept = self
            .repos
            .iter()
            .filter_map(|repo| match crate::live::kept_by(&entries, &repo.path) {
                crate::live::Kept::Open => None,
                kept => Some((repo.id.clone(), kept)),
            })
            .collect();
    }

    /// A change to the list failed: say why, as the other settings do. The
    /// list is read again, so that the page shows what is on disk.
    pub(super) fn fail_agents_change(&mut self, what: &str, error: &cw_core::Error) {
        log::warn!("could not {what} in the list of folders kept from coding agents: {error}");
        self.error = Some(format!("Could not {what}: {error}"));
        self.reload_agents_off();
    }

    pub(super) fn keep_agents_out(&mut self, folder: &str, cx: &mut Context<Self>) {
        let note = match agents_off::add(&cw_core::paths::data_dir(), Path::new(folder)) {
            Ok(Added::Added(entry)) => {
                log::info!("kept coding agents out of {}", entry.display());
                None
            }
            Ok(Added::CoveredBy(entry)) => {
                Some(format!("{} already covers {folder}.", entry.display()))
            }
            Err(error) => {
                self.fail_agents_change("add the folder", &error);
                cx.notify();
                return;
            }
        };
        self.error = None;
        self.reload_agents_off();
        self.settings.agents_note = note;
        cx.notify();
    }

    pub(super) fn let_agents_in(&mut self, folder: &str, cx: &mut Context<Self>) {
        match agents_off::remove(&cw_core::paths::data_dir(), Path::new(folder)) {
            Ok(Removed::Removed(entry)) => {
                log::info!("let coding agents into {} again", entry.display());
                self.error = None;
                self.reload_agents_off();
            }
            Ok(Removed::CoveredBy(entry)) => {
                self.reload_agents_off();
                self.settings.agents_note = Some(format!(
                    "{folder} is not listed itself: {} covers it. Remove that folder instead.",
                    entry.display()
                ));
            }
            Ok(Removed::NotListed) => self.reload_agents_off(),
            Err(error) => self.fail_agents_change("remove the folder", &error),
        }
        cx.notify();
    }

    /// Ask for a folder to keep coding agents out of. Unlike opening a
    /// folder, it needs no backend: the list is a file the app reads itself.
    pub(super) fn pick_agents_folder(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Keep agents out".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let folder = path.to_string_lossy().into_owned();
            _ = this.update(cx, |this, cx| {
                this.run_action(&Action::KeepAgentsOut(folder), cx)
            });
        })
        .detach();
    }
}

/// The list of folders kept from coding agents, or the text that says it
/// cannot be read. The app reads it itself: the backend is not involved.
pub(super) fn read_agents_off() -> Result<Vec<KeptFolder>, String> {
    let dir = cw_core::paths::data_dir();
    agents_off::load(&dir)
        .map(|folders| {
            // Looked up here, once per read, never while a frame is drawn.
            folders
                .into_iter()
                .map(|path| KeptFolder {
                    missing: !path.exists(),
                    path,
                })
                .collect()
        })
        .map_err(|error| {
            log::warn!("the list of folders kept from coding agents cannot be read: {error}");
            agents_off::unreadable(&agents_off::file(&dir))
        })
}
