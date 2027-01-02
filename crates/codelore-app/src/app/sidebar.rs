use crate::*;

impl AppView {
    /// The open repository's notes as the sidebar lists them.
    pub(crate) fn sidebar_notes(&self) -> Vec<sidebar_tree::Note<'_>> {
        self.notes
            .iter()
            .map(|note| sidebar_tree::Note {
                path: &note.path,
                title: &note.title,
                label: names::feature_label(&note.path, note_label(&note.title)).to_string(),
                backstage: note.backstage,
                leads: note.leads,
            })
            .collect()
    }

    /// Whether the sidebar lists the note at `path` behind the scenes.
    pub(crate) fn is_backstage(&self, path: &str) -> bool {
        self.notes
            .iter()
            .any(|note| note.backstage && note.path == path)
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
                let zones = self.sidebar_zones(&notes, text);
                let (rows, at) = sidebar_tree::rows_left(&zones, keyed);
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
                let zones = self.sidebar_zones(&notes, &text);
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

    /// Whether the palette is open and was opened from the sidebar's filter.
    pub(crate) fn palette_came_from_filter(&self, cx: &App) -> bool {
        let filter = self.sidebar_filter.read(cx).focus_handle(cx);
        self.palette_open && self.palette_return.as_ref() == Some(&filter)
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
    /// open, with the folders `joined` into its row.
    pub(crate) fn toggle_folder(&mut self, id: &str, joined: &[String], cx: &mut Context<Self>) {
        self.folders.toggle(id, joined);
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
        let notes = self.sidebar_notes();
        let zones = self.sidebar_zones(&notes, "");
        let mut folders = self.folders.clone();
        if folders.expand_all(sidebar_tree::folder_ids(&zones)) {
            self.folders = folders;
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

    pub(crate) fn sidebar(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let list = self.sidebar_list(window, cx);
        let head = self.sidebar_head(cx);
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
                head,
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

    /// The sidebar's header, with the repository's name and its buttons,
    /// the switch between features and folders, and the filter field under
    /// them while it is shown.
    fn sidebar_head(&self, cx: &mut Context<Self>) -> Div {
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
        let switch = self.features.is_some().then(|| self.sidebar_switch(cx));
        let theme = cx.theme();
        v_flex()
            .when(self.filter_shown, |head| {
                head.capture_any_mouse_down(
                    cx.listener(|this, _: &MouseDownEvent, _, _| this.filter_press_out = false),
                )
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.filter_pressed_out(event, window, cx)
                }))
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
                    // The switch belongs to the header.
                    .when(switch.is_some(), |head| head.pb(px(SWITCH_GAP)))
                    .gap_1()
                    .items_center()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_bold().child(cl_core::APP_NAME))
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
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_filter(window, cx)),
                            ),
                    )
                    .child(
                        IconButton::new("collapse-folders", icons::COLLAPSE_ALL)
                            .tooltip("Collapse all folders")
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| this.collapse_folders(cx))),
                    )
                    .child(
                        IconButton::new("expand-folders", icons::EXPAND_ALL)
                            .tooltip("Expand all folders")
                            .small()
                            .on_click(cx.listener(|this, _, _, cx| this.expand_folders(cx))),
                    ),
            )
            .children(switch)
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
            })
    }
}
