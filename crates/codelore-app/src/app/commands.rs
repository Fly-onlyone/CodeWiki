use crate::*;

impl AppView {
    pub(crate) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_theme_menu(false, window, cx);
        self.palette_open = !self.palette_open;
        self.palette_selected = 0;
        if self.palette_open {
            self.palette_return = window.focused(cx);
            self.palette_input.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.focus(window, cx);
            });
        } else {
            // Back to the field or the link it was opened from.
            let from = self.palette_return.take();
            let from = from.filter(|held| held.is_rendered(window));
            window.focus(from.as_ref().unwrap_or(&self.focus), cx);
        }
        cx.notify();
    }

    /// Hide the sidebar or the details pane, or show it again, and remember
    /// the choice.
    pub(crate) fn toggle_pane(&mut self, pane: Pane, cx: &mut Context<Self>) {
        let open = match pane {
            Pane::Sidebar => &mut self.sidebar_open,
            Pane::Details => &mut self.details_open,
        };
        *open = !*open;
        panes::store(pane, *open);
        cx.notify();
    }

    /// The width the sidebar and the details pane take of this frame, in
    /// pixels.
    pub(crate) fn side_width(&self) -> f32 {
        SIDEBAR_WIDTH * self.sidebar_shown + DETAILS_WIDTH * self.details_shown
    }

    /// How many rows the palette lists in `window`: all it can, but only
    /// whole rows that end inside the window. Every place that lists or
    /// walks the palette asks this, so that the selection never lands on a
    /// row that is not drawn.
    pub(crate) fn palette_rows(window: &Window) -> usize {
        palette::rows_that_fit(window.viewport_size().height / px(1.), PALETTE_ROWS)
    }

    /// At most `rows` entries the palette lists for what is typed now; the
    /// search entry stays the last of them.
    pub(crate) fn palette_matches(&self, rows: usize, cx: &App) -> Vec<palette::Entry> {
        let mut entries = palette::actions();
        // With tabs turned off there is no tab to open or close.
        if !tab_prefs::tabs(cx) {
            entries.retain(|entry| !matches!(entry.command, Command::NewTab | Command::CloseTab));
        }
        match &self.features {
            // Before the notes: a feature leads a note of the same name.
            Some(view) => entries.extend(palette::features(view)),
            None => entries.retain(|entry| {
                !matches!(entry.command, Command::ShowFeatures | Command::ShowFolders)
            }),
        }
        let lost = self.connection.lost() == Some(connection::Lost::MidSession);
        if (self.backend.is_none() && self.busy.is_none()) || lost {
            entries.insert(
                0,
                palette::Entry::new("Reconnect to the backend", "Command", Command::Reconnect),
            );
        }
        // Only an installed copy can start with Windows; the entry says
        // what choosing it does.
        if let Some(on) = autostart::enabled() {
            entries.push(palette::Entry::new(
                if on {
                    "Start with Windows: turn off"
                } else {
                    "Start with Windows: turn on"
                },
                "Setting",
                Command::Autostart(!on),
            ));
        }
        // Judged by the open project's registered folder; a parent entry,
        // or one inside the folder, is changed in Settings, so then neither
        // is offered.
        if let Some(repo) = &self.repo {
            entries.extend(palette::agents_entry(
                self.kept.get(&repo.id).unwrap_or(&live::OPEN),
            ));
        }
        if let Some(release) = self.update.available() {
            entries.insert(
                0,
                palette::Entry::new(
                    // "Update" in the label: it is what someone types.
                    format!("Update CodeLore to {} and restart", release.version),
                    "Command",
                    Command::InstallUpdate,
                ),
            );
        }
        for note in &self.notes {
            entries.push(palette::Entry::new(
                note_name(&note.path),
                "Note",
                Command::Note(note.path.clone()),
            ));
        }
        for theme in themes::entries(cx) {
            entries.push(palette::Entry::new(
                format!("Theme: {}", theme.name),
                "Theme",
                Command::Theme(theme.name.to_string()),
            ));
        }
        if self.repos.len() > 1 {
            for repo in &self.repos {
                entries.push(palette::Entry::new(
                    format!("Switch to {}", repo.name),
                    "Repository",
                    Command::Repo(repo.id.clone()),
                ));
            }
        }
        let query = self.palette_input.read(cx).value().to_string();
        palette::filter(&entries, &query, rows)
    }

    pub(crate) fn run_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.palette_matches(Self::palette_rows(window), cx);
        let index = self.palette_selected.min(entries.len().saturating_sub(1));
        if let Some(entry) = entries.into_iter().nth(index) {
            self.run_command(entry.command, window, cx);
        }
    }

    pub(crate) fn run_command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette_open {
            // What was chosen decides where the keyboard goes, and the
            // sidebar's filter is left.
            let from_filter = self.palette_came_from_filter(cx);
            self.palette_return = None;
            self.toggle_palette(window, cx);
            if from_filter {
                self.fold_filter(window, cx);
            }
        }
        match command {
            Command::Home => self.open_home(cx),
            Command::Note(path) => self.open_note_for_user(path, false, cx),
            Command::Feature { name, .. } => self.open_feature(&name, false, cx),
            Command::Theme(name) => self.select_theme(&name, cx),
            Command::Repo(id) => self.open_repo(&id, cx),
            Command::Search(query) => self.run_search(query, cx),
            Command::Sync => self.sync(cx),
            Command::Review => self.open_review(cx),
            Command::Graph => self.open_graph(cx),
            Command::Hotspots => self.open_hotspots(cx),
            Command::Decisions => {
                self.open_report("Decisions", "decisions", pages::decisions_page, cx)
            }
            Command::DeadCode => {
                self.open_report("Dead code", "dead-code", pages::dead_code_page, cx)
            }
            Command::Health => self.open_report("Code health", "health", pages::health_page, cx),
            Command::Drift => {
                self.open_report("Documentation drift", "doc-drift", pages::drift_page, cx)
            }
            Command::Tests => self.open_report("Tests", "tests", pages::tests_page, cx),
            Command::Coverage => self.open_coverage(cx),
            Command::Security => self.open_report("Security", "security", pages::security_page, cx),
            Command::Refactor => {
                self.open_report("Refactoring plan", "refactor", pages::refactor_page, cx)
            }
            Command::Workspace => {
                self.open_global("Workspace", "/v1/workspace", pages::workspace_page, cx)
            }
            Command::Contracts => self.open_global(
                "API contracts",
                "/v1/workspace/contracts",
                pages::contracts_page,
                cx,
            ),
            Command::Waiting => self.open_waiting(cx),
            Command::Ownership => {
                self.open_report("Ownership", "history", pages::ownership_page, cx)
            }
            Command::Coupling => {
                self.open_report("Change coupling", "history", pages::coupling_page, cx)
            }
            Command::Themes => self.open_theme_menu(window, cx),
            Command::Settings(category) => self.open_settings(category, cx),
            Command::Motion(pref) => {
                motion::set(pref, cx);
                cx.notify();
            }
            Command::ZoomIn => zoom::step_by(1, cx),
            Command::ZoomOut => zoom::step_by(-1, cx),
            Command::ZoomReset => zoom::reset(cx),
            Command::NewTab => self.new_tab(cx),
            Command::CloseTab => self.close_tabs(tab_ops::Close::One(self.active_tab), cx),
            Command::ToggleSidebar => self.toggle_pane(Pane::Sidebar, cx),
            Command::ToggleDetails => self.toggle_pane(Pane::Details, cx),
            Command::FilterNotes => self.focus_filter(cx),
            Command::FindInNote => self.open_find(window, cx),
            Command::CollapseFolders => self.collapse_folders(cx),
            Command::ExpandFolders => self.expand_folders(cx),
            Command::ShowFeatures => self.show_sidebar_by(features::Sidebar::Features, cx),
            Command::ShowFolders => self.show_sidebar_by(features::Sidebar::Folders, cx),
            Command::Reconnect => self.reconnect(cx),
            Command::OpenFolder => self.open_folder(cx),
            Command::OpenLogs => self.open_logs(cx),
            Command::CheckUpdates => {
                // The result shows on the settings page.
                self.open_settings(Some(settings::Category::Updates), cx);
                self.check_for_update(cx);
            }
            Command::InstallUpdate => self.install_update(cx),
            Command::Quit => {
                // The window is open, so a refusal shows where it stands.
                self.quit(cx);
            }
            Command::KeepAgentsOut => {
                if let Some(path) = self.repo.as_ref().map(|repo| repo.path.clone()) {
                    self.run_action(&Action::KeepAgentsOut(path), cx);
                }
            }
            Command::LetAgentsIn => {
                if let Some(path) = self.repo.as_ref().map(|repo| repo.path.clone()) {
                    self.run_action(&Action::LetAgentsIn(path), cx);
                }
            }
            // The page with the switch then shows what Windows has.
            Command::Autostart(on) => {
                self.run_action(&Action::Autostart(on), cx);
                self.open_settings(Some(settings::Category::Appearance), cx);
            }
        }
    }

    /// The command palette, drawn over everything else. `shown` runs from 0
    /// to 1 as it opens and back as it closes; while it closes, the palette
    /// is still drawn but no longer takes input.
    pub(crate) fn palette_view(
        &self,
        shown: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let open = self.palette_open;
        let entries = self.palette_matches(Self::palette_rows(window), cx);
        let selected = self.palette_selected.min(entries.len().saturating_sub(1));
        let (muted, backdrop) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.background.opacity(0.6))
        };
        let mut list = v_flex();
        for (index, entry) in entries.into_iter().enumerate() {
            let command = entry.command;
            list = list.child(
                ListItemButton::new(("palette-entry", index), entry.label)
                    .icon(icons::for_command(&command))
                    .selected(index == selected)
                    .trailing(surfaces::text(Variant::Caption, entry.hint).text_color(muted))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_command(command.clone(), window, cx)
                    })),
            );
        }
        deferred(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .opacity(shown.clamp(0.0, 1.0))
                .bg(backdrop)
                .when(open, |scrim| {
                    scrim.occlude().on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            if this.palette_open {
                                this.toggle_palette(window, cx);
                            }
                        }),
                    )
                })
                .child(
                    h_flex()
                        .w_full()
                        .justify_center()
                        .pt(px(palette::TOP))
                        .child(
                            surfaces::paper(24, cx)
                                .id("palette")
                                .w(px(560.))
                                .overflow_hidden()
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .child(glass::hairline(cx))
                                .child(
                                    div().h(px(palette::FIELD)).p_2().child(
                                        TextField::new("palette-input", &self.palette_input)
                                            .icon(icons::SEARCH),
                                    ),
                                )
                                .child(list.pb_2())
                                // Drops into place as it fades in.
                                .enter("palette-in", Enter::dialog()),
                        ),
                ),
        )
        .with_priority(1)
    }
}
