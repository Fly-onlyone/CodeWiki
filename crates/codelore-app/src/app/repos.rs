use crate::*;

impl AppView {
    /// Ask for a folder, then open it as a repository.
    pub(crate) fn open_folder(&mut self, cx: &mut Context<Self>) {
        if self.backend.is_none() {
            return;
        }
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let path = path.to_string_lossy().into_owned();
            _ = this.update(cx, |this, cx| {
                this.open_repo_folder(path, Landing::FirstPage, cx);
            });
        })
        .detach();
    }

    /// Register `path` with the backend, if it is new, and open it: on its
    /// first page when the user picked the folder, on the view a launch named
    /// when `landing` is [`Landing::Startup`].
    pub(crate) fn open_repo_folder(
        &mut self,
        path: String,
        landing: Landing,
        cx: &mut Context<Self>,
    ) {
        self.run(
            "Opening",
            cx,
            move |b| {
                let id = b.repo_id(&path)?;
                let (repos, missing) = registered_repos(b)?;
                Ok((id, repos, missing))
            },
            move |this, (id, repos, missing), cx| {
                this.take_repos(repos, missing);
                if landing == Landing::Startup {
                    this.open_launched_repo(&id, cx);
                } else {
                    this.open_repo(&id, cx);
                }
            },
        );
    }

    /// Take the repository `id` off the backend's list, as the user asked on
    /// Home. Nothing on disk is deleted, and opening the folder again
    /// registers it under the same id. The open repository closes, so it
    /// waits until no unsaved edits would be lost.
    pub(crate) fn forget_repo(&mut self, id: String, cx: &mut Context<Self>) {
        let open = self.repo.as_ref().is_some_and(|repo| repo.id == id);
        if open && !self.can_leave() {
            cx.notify();
            return;
        }
        let forgotten = id.clone();
        self.run(
            "Removing",
            cx,
            move |b| {
                b.delete(&format!("/v1/repos/{id}"))?;
                log::info!("forgot repository {id}, as asked");
                registered_repos(b)
            },
            move |this, (repos, missing), cx| {
                this.take_repos(repos, missing);
                // Unless another repository was opened meanwhile.
                if this.repo.as_ref().is_some_and(|repo| repo.id == forgotten) {
                    this.close_repo();
                    this.set_page(Page::Home, false);
                }
                cx.notify();
            },
        );
    }

    /// Keep the repositories the backend listed: those whose folders are
    /// there, and those whose folders are not found. The recent list loses
    /// every folder that is no longer registered, and keeps a missing one,
    /// so that it is in its old place when its folder is back.
    pub(crate) fn take_repos(&mut self, repos: Vec<Repo>, missing: Vec<Repo>) {
        let paths: Vec<&str> = repos
            .iter()
            .chain(&missing)
            .map(|repo| repo.path.as_str())
            .collect();
        self.recent = startup::keep_recent(&paths);
        self.repos = repos;
        self.missing = missing;
        self.refresh_agents_off();
    }

    /// The registered repository opened most recently, if any.
    pub(crate) fn newest_recent(&self) -> Option<Repo> {
        self.recent
            .iter()
            .find_map(|path| self.repos.iter().find(|repo| &repo.path == path))
            .cloned()
    }

    /// Whether Home shows its search field now: `live::home_has_search`
    /// over the projects Home lists ([`listed`]).
    pub(crate) fn home_shows_search(&self) -> bool {
        let current = self.repo.as_ref().map(|repo| repo.id.as_str());
        live::home_has_search(listed(&self.repos, &self.repos, &self.kept, current).len())
    }

    /// Show Home, unless it is on screen already.
    pub(crate) fn open_home(&mut self, cx: &mut Context<Self>) {
        if self.backend.is_none() || matches!(self.page, Page::Home) {
            return;
        }
        self.set_page(Page::Home, true);
        cx.notify();
    }

    /// Open the registered repository `id`, as the user picked it: its first
    /// page, or Home while it has no wiki. The open repository keeps its tabs.
    pub(crate) fn open_repo(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.repo.as_ref().is_some_and(|repo| repo.id == id) {
            if self.notes_loaded && self.notes.is_empty() {
                self.open_home(cx);
            } else {
                self.open_first_page(true, cx);
            }
            return;
        }
        if let Some(repo) = self.repos.iter().find(|repo| repo.id == id).cloned() {
            self.select_repo(repo, Landing::FirstPage, cx);
        }
    }

    /// Open the registered repository `id` as a launch that handed over
    /// asked: on the view it named, as a start of the app would. A launch
    /// that named only the repository that is open already changes nothing;
    /// its window came up, and the page stays where the user left it.
    pub(crate) fn open_launched_repo(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.repo.as_ref().is_some_and(|repo| repo.id == id) {
            if self.requested_view.is_some() {
                self.open_startup_view(cx);
                cx.notify();
            } else {
                // No page answers this launch: the next one is not its.
                self.asked = None;
            }
            return;
        }
        if let Some(repo) = self.repos.iter().find(|repo| repo.id == id).cloned() {
            self.select_repo(repo, Landing::Startup, cx);
        }
    }

    pub(crate) fn select_repo(&mut self, repo: Repo, landing: Landing, cx: &mut Context<Self>) {
        if !self.can_leave() {
            cx.notify();
            return;
        }
        self.recent = startup::remember(&repo.path);
        log::info!("repository: {} ({})", repo.name, repo.path);
        let from_home = matches!(self.page, Page::Home);
        // Each repository has folders of its own, as they were left when
        // the setting keeps them.
        self.folders = sidebar_tree::load(&repo.id);
        self.shown_note = None;
        // The filter's text and the rows it left are the other
        // repository's: Enter would open one of its notes here.
        self.sidebar_matches.clear();
        self.filter_reset = true;
        self.repo = Some(repo);
        // Nothing of the repository left behind may show, on Home least of
        // all, while the new one loads.
        self.notes.clear();
        self.notes_loaded = false;
        self.features = None;
        self.list_rev = None;
        self.pending_proposals.clear();
        self.history.clear();
        if from_home && matches!(landing, Landing::FirstPage | Landing::Review) {
            // Back leads to Home, where the repository was picked.
            self.history.push(Page::Home);
        }
        self.tabs.truncate(1);
        self.active_tab = 0;
        self.forget_waiting();
        self.refresh(landing, cx);
    }

    /// Reload the note list and proposals, then go where `landing` says. A
    /// repository with no wiki lands on Home, which offers to sync it. The
    /// waiting notes are read beside them.
    pub(crate) fn refresh(&mut self, landing: Landing, cx: &mut Context<Self>) {
        let Some(repo) = self.repo.clone() else {
            return;
        };
        let rev = self.backend_status.notes_rev;
        self.run(
            "Loading",
            cx,
            move |b| load_notes(b, &repo.id),
            move |this, (listed, proposals), cx| {
                this.take_notes(listed, &proposals, rev, cx);
                match landing {
                    Landing::Stay => {}
                    _ if this.notes.is_empty() => {
                        this.history.clear();
                        this.set_page(Page::Home, false);
                    }
                    Landing::FirstPage => this.open_first_page(false, cx),
                    Landing::Startup => this.open_startup_view(cx),
                    Landing::Review => {
                        this.show_review(review_view::Show::Page { remember: false }, cx)
                    }
                }
            },
        );
        // The open repository's proposals load with its notes: a count that
        // rises meanwhile is known to the app, not news.
        self.review.own_work = true;
        self.load_waiting(cx);
    }

    /// Keep the open repository's notes, as the backend listed them when the
    /// app knew its `notes_rev` to be `rev`. The sidebar and the palette show
    /// them. The proposals are left alone: a list read because the notes
    /// changed must not count a proposal as known before its notice.
    pub(crate) fn take_note_list(
        &mut self,
        notes: Vec<NoteInfo>,
        rev: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        self.notes = notes;
        self.notes_loaded = true;
        self.list_rev = rev;
        // The rows the filter leaves are those of the notes as they are
        // now, which a sync may have added to or taken from.
        let filter = if self.filter_reset {
            String::new()
        } else {
            self.sidebar_filter.read(cx).value().to_string()
        };
        let keyed = self.filter_highlight().map(str::to_string);
        self.filter_notes(&filter, keyed.as_deref(), cx);
    }

    /// Keep the open repository's notes, features and pending proposals, as
    /// the backend listed them; `rev` as for `take_note_list`.
    pub(crate) fn take_notes(
        &mut self,
        listed: Listed,
        proposals: &Value,
        rev: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        // The sidebar groups the notes by the features.
        self.take_features(listed.features);
        self.take_note_list(listed.notes, rev, cx);
        self.pending_proposals = review::pending(proposals);
        // What was decided, here or elsewhere, is no longer selected.
        let pending = self.review_order();
        self.review.selection.retain(&pending);
        // New proposals are counted from what the app has just loaded: those
        // of its own sync are no news, however fast the sync ran.
        if let Some(repo) = &self.repo {
            review::loaded(
                &mut self.review.counts,
                &repo.id,
                self.pending_proposals.len(),
            );
            review::loaded(
                &mut self.review.ids,
                &repo.id,
                pending.iter().cloned().collect(),
            );
        }
        self.review_queue_grew(cx);
    }

    /// Show the view the launch named (its second argument, or that of the
    /// last launch that handed over), so that other tools can open the app
    /// on a note or a view; Home when there is none, or the first page when
    /// "Open the last repository" is on. `home:` is always Home.
    pub(crate) fn open_startup_view(&mut self, cx: &mut Context<Self>) {
        let first = self.requested_view.clone().unwrap_or_default();
        if first.is_empty() && startup::open_last() {
            // Back leads to Home, as after a pick there.
            self.history.push(Page::Home);
            self.open_first_page(false, cx);
            return;
        }
        if first.is_empty() || first == "home:" {
            self.set_page(Page::Home, false);
            return;
        }
        if first == "graph:" {
            self.open_graph(cx);
            return;
        }
        if first == "review:" {
            self.show_review(review_view::Show::Page { remember: false }, cx);
            return;
        }
        // What the software does, whatever the sidebar shows; an older
        // backend has the wiki map to say it.
        if first == "features:" {
            if self.features.is_some() {
                self.set_page(Page::Features, false);
            } else {
                self.open_first_page(false, cx);
            }
            return;
        }
        if let Some(name) = first.strip_prefix("feature:") {
            self.open_feature_named(name, cx);
            return;
        }
        // Forms used to open the app on a view from a script.
        if let Some(note) = first.strip_prefix("agent:") {
            self.open_note_as(note.to_string(), Place::Here { remember: false }, true, cx);
            return;
        }
        if let Some(note) = first.strip_prefix("edit:") {
            self.pending_edit = Some(self.page_serial);
            self.open_note(note.to_string(), false, cx);
            return;
        }
        if let Some(query) = first.strip_prefix("palette:") {
            self.pending_palette = Some(query.to_string());
            self.set_page(Page::Home, false);
            cx.notify();
            return;
        }
        // `settings:` opens the settings; `settings:search` one of their
        // categories, by its slug.
        if let Some(slug) = first.strip_prefix("settings:") {
            let category = settings::Category::from_slug(slug);
            self.pending_command = Some(Command::Settings(Some(category)));
            cx.notify();
            return;
        }
        let command = startup_command(&first);
        if let Some(command) = command {
            // The theme menu opens over a page, not in place of one, and it
            // hangs from the toolbar, which Home does not have.
            let over_map = command == Command::Themes;
            self.pending_command = Some(command);
            if over_map {
                self.open_note(WIKI_MAP.into(), false, cx);
            }
            cx.notify();
            return;
        }
        // A word with a colon that names no view is a mistyped view, not a
        // note: trying it as a note would leave a blank page behind.
        if names_no_view(&first) {
            self.set_page(Page::Home, false);
            // After `set_page`, which clears the error of the page it leaves.
            self.error = Some(format!(
                "CodeLore has no view named '{first}'. It opened Home."
            ));
            cx.notify();
            return;
        }
        match first.strip_prefix("file:") {
            Some(path) => self.open_file(path.to_string(), cx),
            None => self.open_note(first, false, cx),
        }
    }

    /// The backend to stop when the app ends: the one it uses, whoever
    /// started it. Not one named by `CODELORE_URL`, which is not this app's
    /// to stop, and none while an update is installed, which has stopped it
    /// already and may have started the next version's.
    pub(crate) fn backend_to_stop(&self) -> Option<Backend> {
        if stops_backend_on_quit(cl_client::uses_remote(), self.update.installing()) {
            self.backend.clone()
        } else {
            None
        }
    }

    /// Close the editor before leaving the page. Returns false, with a
    /// message, when unsaved edits would be lost.
    pub(crate) fn can_leave(&mut self) -> bool {
        if self.editing.as_ref().is_some_and(|e| e.dirty) {
            self.error = Some("Save or discard your edits first.".into());
            return false;
        }
        self.editing = None;
        true
    }
}

/// The view a start argument such as `health:` names, if it is one that a
/// command opens.
pub(crate) fn startup_command(argument: &str) -> Option<Command> {
    match argument {
        "themes:" => Some(Command::Themes),
        "decisions:" => Some(Command::Decisions),
        "health:" => Some(Command::Health),
        "hotspots:" => Some(Command::Hotspots),
        "waiting:" => Some(Command::Waiting),
        "dead-code:" => Some(Command::DeadCode),
        "drift:" => Some(Command::Drift),
        "tests:" => Some(Command::Tests),
        "ownership:" => Some(Command::Ownership),
        "coupling:" => Some(Command::Coupling),
        "workspace:" => Some(Command::Workspace),
        "contracts:" => Some(Command::Contracts),
        "coverage:" => Some(Command::Coverage),
        "security:" => Some(Command::Security),
        "refactor:" => Some(Command::Refactor),
        _ => None,
    }
}

/// Whether a start argument is a view name (it ends in a colon) that no view
/// has. `file:` and the forms with a suffix are handled before; a drive such
/// as `C:` is a path, not a view.
pub(crate) fn names_no_view(argument: &str) -> bool {
    let drive = argument.len() == 2 && argument.as_bytes()[0].is_ascii_alphabetic();
    argument.ends_with(':') && !drive && argument != "file:" && startup_command(argument).is_none()
}

/// The registered repositories, split into those whose folders are there and
/// those whose folders are gone. A backend from before the list said so
/// counts every folder as there.
pub(crate) fn parse_repos(value: &Value) -> (Vec<Repo>, Vec<Repo>) {
    let (present, missing): (Vec<_>, Vec<_>) = value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let repo = Repo {
                id: r["id"].as_str()?.to_string(),
                name: r["name"].as_str()?.to_string(),
                path: r["path"].as_str().unwrap_or("").to_string(),
                worktree_of: r["worktree_of"].as_str().map(str::to_string),
            };
            Some((repo, r["present"].as_bool().unwrap_or(true)))
        })
        .partition(|(_, present)| *present);
    let repos = |list: Vec<(Repo, bool)>| list.into_iter().map(|(repo, _)| repo).collect();
    (repos(present), repos(missing))
}

/// The registered repositories whose folders are there, and those whose
/// folders are not found. Nothing is forgotten here: a folder can be away
/// for a while. Blocks; run it off the UI thread.
pub(crate) fn registered_repos(backend: &Backend) -> Result<(Vec<Repo>, Vec<Repo>), String> {
    Ok(parse_repos(&backend.get("/v1/repos")?))
}

/// A backend just reached, with its registered repositories (those whose
/// folders are there, and those whose folders are not found) and the id of
/// the folder the app was started on.
pub(crate) type Reached = (Backend, Vec<Repo>, Vec<Repo>, Option<String>);

/// Reach a backend as `attempt` allows and list its repositories. With
/// `register`, also register the folder the app was started on; failure
/// there is not fatal, the user may have other repositories. `current` is the
/// backend in use, which a replace stops first. Blocks; run it off the UI
/// thread.
pub(crate) fn reach(
    attempt: connection::Attempt,
    register: bool,
    current: Option<Backend>,
) -> Result<Reached, String> {
    let backend = match (attempt, current) {
        (connection::Attempt::Replace, Some(hung)) => hung.replace()?,
        (connection::Attempt::Full | connection::Attempt::Replace, _) => Backend::connect()?,
        (connection::Attempt::ProbeOnly, _) => Backend::find()?.ok_or("no backend is running")?,
    };
    let opened = register
        .then(startup::repo)
        .flatten()
        .and_then(|path| backend.repo_id(&path).ok());
    let (repos, missing) = registered_repos(&backend)?;
    Ok((backend, repos, missing, opened))
}

/// What the sidebar lists of a repository, as the backend answered: its notes
/// and what its software does. They are read together, because the sidebar
/// groups the one by the other.
pub(crate) struct Listed {
    pub(crate) notes: Vec<NoteInfo>,
    /// `None` from a backend that does not know the route; an error does not
    /// keep the notes from being shown.
    pub(crate) features: Result<Option<features::View>, String>,
}

/// The notes of repository `id` with its features. Blocks; run it off the UI
/// thread.
pub(crate) fn load_list(backend: &Backend, id: &str) -> Result<Listed, String> {
    let notes = backend.get(&format!("/v1/repos/{id}/notes"))?;
    let answer = backend.get_optional(&format!("/v1/repos/{id}/features"));
    Ok(Listed {
        notes: parse_notes(&notes),
        features: answer.map(|answer| answer.as_ref().map(features::parse)),
    })
}

/// [`load_list`], with the proposals of the repository.
pub(crate) fn load_notes(backend: &Backend, id: &str) -> Result<(Listed, Value), String> {
    let listed = load_list(backend, id)?;
    let proposals = backend.get(&format!("/v1/repos/{id}/proposals"))?;
    Ok((listed, proposals))
}

/// How many notes auto explaining explains in a session, or `None` while it
/// is off: `auto-explain.txt` and `auto-explain-count.txt` in the data
/// directory, which the app reads itself, as it does the folders kept from
/// agents.
pub(crate) fn read_auto_explain() -> Option<cl_core::auto_explain::Count> {
    let data = cl_core::paths::data_dir();
    cl_core::auto_explain::load(&data).then(|| cl_core::auto_explain::load_count(&data))
}

pub(crate) fn parse_notes(value: &Value) -> Vec<NoteInfo> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|n| {
            Some(NoteInfo {
                path: n["path"].as_str()?.to_string(),
                title: n["title"].as_str()?.to_string(),
                state: n["state"].as_str().unwrap_or("").to_string(),
                // An older backend says neither.
                backstage: n["backstage"].as_bool().unwrap_or(false),
                leads: n["leads"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

/// The projects Home lists from `repos`. A worktree is no project; the one
/// that is open (`current`) is still shown, so that Home says where the app
/// is. A project's row says how many worktrees it has, counted in `all`.
/// Home's list, its search and the keys of the search all go by this.
pub(crate) fn listed<'a>(
    repos: &'a [Repo],
    all: &'a [Repo],
    kept: &'a std::collections::HashMap<String, live::Kept>,
    current: Option<&str>,
) -> Vec<live::Project<'a>> {
    repos
        .iter()
        .filter(|repo| repo.worktree_of.is_none() || current == Some(repo.id.as_str()))
        .map(|repo| live::Project {
            id: &repo.id,
            name: &repo.name,
            path: &repo.path,
            kept: kept.get(&repo.id).unwrap_or(&live::OPEN),
            worktrees: all
                .iter()
                .filter(|other| other.worktree_of.as_deref() == Some(repo.id.as_str()))
                .count(),
            // By name when the repository is registered, else by the id the
            // backend gave.
            worktree_of: repo.worktree_of.as_deref().map(|main| {
                all.iter()
                    .find(|other| other.id == main)
                    .map_or(main, |other| other.name.as_str())
            }),
        })
        .collect()
}
