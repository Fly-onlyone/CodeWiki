use crate::*;

impl AppView {
    /// The open repository's notes as the sidebar lists them.
    pub(crate) fn sidebar_notes(&self) -> Vec<sidebar_tree::Note<'_>> {
        self.notes
            .iter()
            .map(|note| sidebar_tree::Note {
                path: &note.path,
                title: &note.title,
                label: match note.title.as_str() {
                    "_index" => "Overview".to_string(),
                    WIKI_MAP => "Wiki map".to_string(),
                    title => title.to_string(),
                },
            })
            .collect()
    }

    /// The sidebar's filter now holds `text`: list the notes it leaves for
    /// the keys, with the note at `keyed` highlighted when it is still
    /// left, else none.
    pub(crate) fn filter_notes(&mut self, text: &str, keyed: Option<&str>, cx: &mut Context<Self>) {
        if text.trim().is_empty() {
            self.sidebar_matches.clear();
        } else {
            let (targets, at): (Vec<live::HitTarget>, _) = {
                let notes = self.sidebar_notes();
                let (rows, at) = sidebar_tree::rows_left(&notes, text, keyed);
                let targets = rows
                    .into_iter()
                    .map(|note| live::HitTarget {
                        icon: icons::NOTE,
                        label: note.label.clone(),
                        detail: String::new(),
                        code: false,
                        action: Action::Note(note.path.to_string()),
                    })
                    .collect();
                (targets, at)
            };
            self.sidebar_matches
                .show_targets(text, vec![("Notes", targets)]);
            self.sidebar_matches.set_highlighted(at);
        }
        cx.notify();
    }

    /// Empty the sidebar's filter, which gives the tree back as it was, and
    /// hide its field. The focus goes to the app when the field had it, or
    /// it would be on a field that is not drawn.
    pub(crate) fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        self.filter_shown = false;
        self.filter_focus_pending = false;
        self.sidebar_filter
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.filter_notes("", None, cx);
    }

    /// A mouse button went down outside the sidebar's header and the filter
    /// field while the field is shown. The left button folds the field when
    /// it is released, not now: folding moves the tree up, and a row that
    /// moved from under the pointer before the release would not be clicked.
    /// Another button folds it at once.
    pub(crate) fn filter_pressed_out(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Left {
            self.filter_press_out = true;
        } else {
            self.fold_filter(window, cx);
        }
    }

    /// The left button was released outside the sidebar's header and the
    /// filter field: fold the field if the press began outside them too. A
    /// drag out of the field, which selects its text, leaves it shown.
    pub(crate) fn filter_released_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.filter_press_out) {
            self.fold_filter(window, cx);
        }
    }

    /// The sidebar's filter was left: a click outside the sidebar's header
    /// and the field, or the focus gone elsewhere. The field hides and the
    /// filter stays, which the search icon shows; the icon brings the field
    /// back with its text. The keys go back to the app, or they would reach
    /// a field that is not drawn: a control's press never moves the focus.
    pub(crate) fn fold_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter_press_out = false;
        if !self.filter_shown {
            return;
        }
        if self.filter_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        self.filter_shown = false;
        self.filter_focus_pending = false;
        cx.notify();
    }

    /// The search icon of the sidebar: show the filter and put the focus in
    /// it, or empty and hide it.
    pub(crate) fn toggle_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filter_shown {
            self.clear_filter(window, cx);
        } else {
            self.show_filter();
        }
        cx.notify();
    }

    /// Show the sidebar's filter. The field is not drawn yet, so its input
    /// takes the focus in the next frame.
    pub(crate) fn show_filter(&mut self) {
        self.filter_press_out = false;
        self.filter_shown = true;
        self.filter_focus_pending = true;
    }

    /// Enter in the sidebar's filter: the note the keys highlight, or the
    /// first one matched by its name, or the first one left.
    pub(crate) fn open_filtered(&mut self, cx: &mut Context<Self>) {
        let chosen = match self.filter_highlight() {
            Some(path) => Some(path.to_string()),
            None => {
                let text = self.sidebar_filter.read(cx).value().to_string();
                let notes = self.sidebar_notes();
                let zones = sidebar_tree::layout(&notes, &text);
                sidebar_tree::first_match(&zones)
                    .filter(|_| !text.trim().is_empty())
                    .map(str::to_string)
            }
        };
        if let Some(path) = chosen {
            self.open_note_for_user(path, false, cx);
        }
    }

    /// The note the keys highlight in the sidebar's filtered list.
    pub(crate) fn filter_highlight(&self) -> Option<&str> {
        match self.sidebar_matches.chosen().map(|hit| &hit.action) {
            Some(Action::Note(path)) => Some(path),
            _ => None,
        }
    }

    /// Whether the sidebar's filter has the focus.
    pub(crate) fn filter_focused(&self, window: &Window, cx: &App) -> bool {
        self.sidebar_filter
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }

    /// Escape in the sidebar's filter: one press empties it, which gives the
    /// tree back as it was, hides the field and leaves it.
    pub(crate) fn filter_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.clear_filter(window, cx);
        cx.notify();
    }

    /// Show the sidebar, if it is hidden, and its filter, and put the focus
    /// in the filter.
    pub(crate) fn focus_filter(&mut self, cx: &mut Context<Self>) {
        if !self.sidebar_open {
            self.toggle_pane(Pane::Sidebar, cx);
        }
        self.show_filter();
        cx.notify();
    }

    /// Open the sidebar's folder `id` when it is closed, close it when it is
    /// open.
    pub(crate) fn toggle_folder(&mut self, id: &str, cx: &mut Context<Self>) {
        self.folders.toggle(id);
        self.save_folders();
        cx.notify();
    }

    /// Close every folder of the sidebar, that of the note on show too.
    pub(crate) fn collapse_folders(&mut self, cx: &mut Context<Self>) {
        if self.folders.collapse_all() {
            self.save_folders();
        }
        cx.notify();
    }

    /// Open every folder of the sidebar.
    pub(crate) fn expand_folders(&mut self, cx: &mut Context<Self>) {
        let ids = sidebar_tree::folder_ids(self.notes.iter().map(|note| note.path.as_str()));
        if self.folders.expand_all(ids.iter().map(String::as_str)) {
            self.save_folders();
        }
        cx.notify();
    }

    /// Keep which folders are open for the open repository, when the
    /// setting says to.
    pub(crate) fn save_folders(&self) {
        if let Some(repo) = &self.repo {
            sidebar_tree::store(&repo.id, &self.folders);
        }
    }

    pub(crate) fn sidebar(&self, cx: &mut Context<Self>) -> Div {
        let current = match &self.page {
            Page::Note { path, .. } => path.as_str(),
            _ => "",
        };
        let notes = self.sidebar_notes();
        let filter = self.sidebar_filter.read(cx).value().to_string();
        let filtering = !filter.trim().is_empty();
        let keyed = self.filter_highlight();
        // The row whose menu is open is marked while it is.
        let menu_on = match self.context_menu.as_ref().map(|menu| &menu.target) {
            Some(MenuTarget::Note(path)) => path.as_str(),
            _ => "",
        };
        let reveal = self.reveal.as_ref();
        let item = |row: &sidebar_tree::Row, level: usize, cx: &mut Context<Self>| {
            let note = row.note;
            let path = note.path.to_string();
            let pressed = path.clone();
            let view = cx.entity().downgrade();
            let placed = reveal
                .filter(|reveal| reveal.path == note.path)
                .map(|reveal| reveal.row.clone());
            let icon = match note.title {
                "_index" => icons::OVERVIEW,
                WIKI_MAP => icons::MAP,
                _ => icons::NOTE,
            };
            ListItemButton::new(
                SharedString::from(format!("note:{}", note.path)),
                note.label.clone(),
            )
            .found(row.matched.clone())
            .icon(icon)
            .tint(icons::tint(icon, cx))
            .level(level)
            .selected(note.path == current)
            .highlighted((!menu_on.is_empty() && note.path == menu_on) || keyed == Some(note.path))
            .placed(placed)
            // Ctrl+click opens the note in a tab of its own.
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                this.open_note_for_user(path.clone(), event.modifiers().control, cx)
            }))
            .on_secondary(move |button, at, window, cx| {
                _ = view.update(cx, |this, cx| {
                    this.note_secondary(pressed.clone(), button, at, window, cx)
                });
            })
        };

        let mut list = v_flex().pb_2();
        let zones = sidebar_tree::layout(&notes, &filter);
        if filtering && zones.is_empty() {
            list = list.child(
                surfaces::text(Variant::Body2, "No notes match")
                    .px_4()
                    .py_3()
                    .text_color(cx.theme().muted_foreground),
            );
        }
        for zone in zones {
            let label = if zone.name.is_empty() {
                "Vault".to_string()
            } else {
                zone_label(zone.name)
            };
            list = list.child(list::subheader(label, cx));
            for folder in zone.folders {
                let Some(id) = folder.id else {
                    for row in &folder.rows {
                        list = list.child(item(row, 0, cx));
                    }
                    continue;
                };
                let rows: Vec<ListItemButton> =
                    folder.rows.iter().map(|r| item(r, 1, cx)).collect();
                let folder_row = ListFolder::new(
                    format!("folder:{id}"),
                    folder.name.to_string(),
                    icons::FOLDER,
                    icons::EXPAND,
                )
                .tint(icons::tint(icons::FOLDER, cx))
                .rows(rows);
                // While the filter holds text, every folder it leaves is
                // shown open, and the remembered set is left as it is.
                let folder_row =
                    folder_row.open(sidebar_tree::drawn_open(&self.folders, &id, filtering));
                list = list.child(if filtering {
                    folder_row.found(folder.matched)
                } else {
                    folder_row.on_toggle(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_folder(&id, cx)),
                    )
                });
            }
        }

        // A filter the hidden field still holds keeps the icon switched on,
        // and its tooltip says what the tree is filtered by.
        let filter_text = self.sidebar_filter.read(cx).value().to_string();
        let filter_tip = if !self.filter_shown && !filter_text.is_empty() {
            format!("Filter notes: {filter_text}")
        } else {
            "Filter notes".to_string()
        };
        let filter_on = self.filter_shown || !filter_text.is_empty();
        let reveal = self.filter_reveal;
        let theme = cx.theme();
        v_flex()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(theme.sidebar, cx)))
            .text_color(theme.sidebar_foreground)
            .child(
                // The header and the filter field: a click anywhere else
                // leaves the field. The icon is inside, so it still toggles.
                v_flex()
                    .when(self.filter_shown, |head| {
                        head.capture_any_mouse_down(cx.listener(
                            |this, _: &MouseDownEvent, _, _| this.filter_press_out = false,
                        ))
                        .on_mouse_down_out(cx.listener(
                            |this, event: &MouseDownEvent, window, cx| {
                                this.filter_pressed_out(event, window, cx)
                            },
                        ))
                        .on_mouse_up_out(
                            MouseButton::Left,
                            cx.listener(|this, _: &MouseUpEvent, window, cx| {
                                this.filter_released_out(window, cx)
                            }),
                        )
                    })
                    .child(
                        h_flex()
                            .pl_4()
                            .pr_2()
                            .py_3()
                            .gap_1()
                            .items_center()
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().font_bold().child(cw_core::APP_NAME))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .truncate()
                                            .child(
                                                self.repo
                                                    .as_ref()
                                                    .map(|r| r.name.clone())
                                                    .unwrap_or_default(),
                                            ),
                                    ),
                            )
                            .child(
                                IconButton::new("filter-notes", icons::SEARCH)
                                    .toggled(filter_on)
                                    .tooltip(filter_tip)
                                    .small()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_filter(window, cx)
                                    })),
                            )
                            .child(
                                IconButton::new("collapse-folders", icons::COLLAPSE_ALL)
                                    .tooltip("Collapse all folders")
                                    .small()
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.collapse_folders(cx)),
                                    ),
                            )
                            .child(
                                IconButton::new("expand-folders", icons::EXPAND_ALL)
                                    .tooltip("Expand all folders")
                                    .small()
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.expand_folders(cx)),
                                    ),
                            ),
                    )
                    // The field's row grows and fades in as it opens, and back
                    // as it hides, so the tree under it slides.
                    .when(reveal > 0.0, |head| {
                        head.child(
                            div()
                                .h(px(FILTER_ROW_HEIGHT * reveal))
                                .flex_shrink_0()
                                .overflow_hidden()
                                .opacity(reveal)
                                .child(
                                    div().px_3().pb(px(FILTER_ROW_GAP)).child(
                                        TextField::new("sidebar-filter", &self.sidebar_filter)
                                            .icon(icons::SEARCH),
                                    ),
                                ),
                        )
                    }),
            )
            // Scrolled through a handle of the view's own, so that a note can
            // be revealed in it (`reveal_note`).
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .id("vault")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.sidebar_scroll)
                            .child(list),
                    )
                    .vertical_scrollbar(&self.sidebar_scroll),
            )
            // The way into the settings stays in view under the notes,
            // however long their list is.
            .child(glass::hairline(cx))
            .child(self.settings_entry(cx))
    }
}
