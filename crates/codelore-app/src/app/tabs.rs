use crate::*;

/// `tabs.rs`, `GAP` and `LABEL_MAX`: between the parts of a tab, and the
/// widest its label gets.
const TAB_GAP: f32 = 4.0;
const TAB_LABEL_MAX: f32 = 180.0;
const TAB_ICON: f32 = 16.0;

impl AppView {
    /// Say in the log, once for each page, that it was drawn with its data,
    /// and what arrived for it afterwards (`ready.rs`). Called while a frame
    /// is built; the lines are written once that frame is drawn and shown.
    pub(crate) fn announce_page(&mut self, cx: &mut Context<Self>) {
        if let Some(fill) = self.page_filled.take() {
            let line = ready::filled(fill);
            cx.defer(move |_| log::info!(target: ready::TARGET, "{line}"));
        }
        if self.page_announced == Some(self.page_serial) {
            return;
        }
        // Work that is running, or a start argument still to be carried out,
        // is about to change the page.
        let holds = ready::Holds {
            busy: self.busy.is_some(),
            command: self.pending_command.is_some(),
            edit: self.pending_edit.is_some(),
            palette: self.pending_palette.is_some(),
            settling: self.start_settling,
        };
        if holds.any() {
            return;
        }
        let facts = ready::Facts {
            connected: self.backend.is_some(),
            repo_open: self.repo.is_some(),
            notes_loaded: self.notes_loaded,
            waiting_loaded: self.waiting.is_some(),
            settings_loaded: self.settings.loaded(),
        };
        let Some(kind) = ready::kind(&self.page, facts) else {
            return;
        };
        self.page_announced = Some(self.page_serial);
        let line = ready::drawn(&kind, self.asked.take().as_deref());
        cx.defer(move |_| log::info!(target: ready::TARGET, "{line}"));
    }

    pub(crate) fn set_page(&mut self, page: Page, remember: bool) {
        // The result of a run that came after another page was asked for.
        if self.runs.hold_page {
            self.runs.page_kept = true;
            return;
        }
        if !self.can_leave() {
            return;
        }
        let previous = std::mem::replace(&mut self.page, page);
        if remember && !matches!(previous, Page::Message(_) | Page::Notice(_)) {
            self.history.push(previous);
            if self.history.len() > 50 {
                self.history.remove(0);
            }
        }
        self.show_page();
    }

    /// Rebuild the viewer for `self.page` after it changed.
    pub(crate) fn show_page(&mut self) {
        // An error is about the page it was met on: the next page, Back or
        // another tab does not carry it along.
        self.error = None;
        self.page_serial += 1;
        self.runs.asked();
        // A glide belongs to the page it was asked on, and the details of
        // the next page start at their top.
        self.outline_jump = None;
        self.details_scroll.set_offset(point(px(0.), px(0.)));
        self.figures = match &self.page {
            Page::Note { figures, .. } => figures.clone(),
            _ => Vec::new(),
        };
        // The diagram in the viewer belongs to the page that was left.
        self.diagram_open = false;
        self.retire_viewer_pictures();
        // The fences of the app's own in this page's text carry this value
        // for as long as the page, whatever prepares its text again.
        self.fence_nonce = markdown::nonce();
        // The switch is a file another program may change; read it whenever
        // the page opens, by a click, Back or a tab.
        if matches!(self.page, Page::Waiting) {
            self.auto_explain = read_auto_explain();
        }
        // Who decides proposals is a file this app and the backend share; the
        // review page is drawn every frame, so it is read once, here.
        if matches!(self.page, Page::Review { .. }) {
            self.review.mode = cl_core::proposal_review::load();
        }
        // A choice that needs a second click does not outlive the settings
        // page it was asked on.
        if !matches!(self.page, Page::Settings(_)) {
            self.settings.disarm_review();
        }
        // Home opens ready to type in its search, with nothing in it.
        self.home_opening = if matches!(self.page, Page::Home) {
            HomeOpening::Asked
        } else {
            HomeOpening::Over
        };
        self.home_highlight = 0;
        // The menu hangs from the toolbar of the page that was left.
        self.recent_menu_open = false;
        // The note on show, when it changed, has its folder open in the
        // sidebar. Among the features it is also brought into view: nothing
        // about a note says which feature it is in.
        let shown = match &self.page {
            Page::Note { path, .. } => Some(path.clone()),
            Page::Feature(name) => Some(sidebar_features::feature_id(name)),
            _ => None,
        };
        if let Some(shown) = shown
            && sidebar_tree::opens_folder(self.shown_note.as_deref(), &shown)
        {
            self.shown_note = Some(shown);
            self.show_row_of_page(self.by_feature().is_some());
        }
        self.prepare_page();
    }

    /// What has the focus is not in the frame just drawn: a link of the note
    /// that Enter followed left with its note, or a field that opens is still
    /// to be drawn. The keys go to no handler meanwhile, so Ctrl+K would open
    /// nothing until a click.
    pub(crate) fn focus_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match window.focused(cx) {
            Some(held) => {
                // What was drawn until now left with its page; what never was
                // is on its way.
                let left = self.focus_drawn.as_ref() == Some(&held);
                let frames = if left { FRAMES_LEFT } else { FRAMES_ADRIFT };
                self.focus_adrift = Some((held, frames));
                doc_view::notify_after_draw(cx.entity_id(), cx);
            }
            None => window.focus(&self.focus, cx),
        }
    }

    /// Look again at a focus that was on nothing drawn, before a frame: the
    /// app takes it once its frames are over ([`focus_adrift`]).
    pub(crate) fn follow_adrift_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_drawn = window
            .focused(cx)
            .filter(|held| held.is_rendered(window))
            .or(self.focus_drawn.take());
        let Some((held, frames)) = self.focus_adrift.take() else {
            return;
        };
        match focus_adrift(held.is_focused(window), held.is_rendered(window), frames) {
            Adrift::Over => {}
            Adrift::Wait(frames) => {
                self.focus_adrift = Some((held, frames));
                doc_view::notify_after_draw(cx.entity_id(), cx);
            }
            Adrift::ToApp => window.focus(&self.focus, cx),
        }
    }

    pub(crate) fn stash_tab(&mut self) {
        let tab = &mut self.tabs[self.active_tab];
        tab.page = self.page.clone();
        tab.history = std::mem::take(&mut self.history);
        tab.reload = false;
    }

    /// Show the active tab's page. Returns whether its note must load again
    /// (`Tab::reload`).
    pub(crate) fn load_tab(&mut self) -> bool {
        let tab = &mut self.tabs[self.active_tab];
        self.page = tab.page.clone();
        self.history = std::mem::take(&mut tab.history);
        let reload = std::mem::take(&mut tab.reload);
        self.show_page();
        reload
    }

    pub(crate) fn activate_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index == self.active_tab || index >= self.tabs.len() {
            return;
        }
        if !self.can_leave() {
            cx.notify();
            return;
        }
        self.stash_tab();
        self.active_tab = index;
        if self.load_tab() {
            self.reload_note(cx);
        }
        cx.notify();
    }

    /// Open a new tab on the current page, so one copy can stay put while
    /// the other navigates.
    pub(crate) fn new_tab(&mut self, cx: &mut Context<Self>) {
        // With tabs turned off there is one view.
        if !tab_prefs::tabs(cx) {
            return;
        }
        // The placeholder before a page loads has nothing to copy: a blank
        // second tab would be no use, so that tab opens Home.
        let page = match &self.page {
            Page::Message(text) if text.is_empty() => Page::Home,
            page => page.clone(),
        };
        self.push_tab(page, cx);
    }

    /// Show `page` in a new tab after the others.
    pub(crate) fn push_tab(&mut self, page: Page, cx: &mut Context<Self>) {
        if !self.can_leave() {
            cx.notify();
            return;
        }
        self.stash_tab();
        self.tabs.push(Tab::new(page));
        self.active_tab = self.tabs.len() - 1;
        self.load_tab();
        cx.notify();
    }

    /// The page of the tab at `index`. The active tab's lives in the view.
    pub(crate) fn tab_page(&self, index: usize) -> Option<&Page> {
        if index == self.active_tab {
            Some(&self.page)
        } else {
            self.tabs.get(index).map(|tab| &tab.page)
        }
    }

    /// The tab that shows the note at `path`, if one does.
    pub(crate) fn tab_with_note(&self, path: &str) -> Option<usize> {
        (0..self.tabs.len()).find(|&index| {
            matches!(self.tab_page(index), Some(Page::Note { path: shown, .. }) if shown == path)
        })
    }

    /// Show a note that loaded for a tab of its own. A tab that already
    /// shows it, such as one opened by a second click while the first
    /// loaded, is shown instead.
    pub(crate) fn show_in_new_tab(&mut self, page: Page, cx: &mut Context<Self>) {
        if let Page::Note { path, .. } = &page
            && let Some(index) = self.tab_with_note(path)
        {
            self.activate_tab(index, cx);
            return;
        }
        self.push_tab(page, cx);
    }

    /// Close the tabs `close` names. Closing them all leaves one tab, on
    /// the first page.
    pub(crate) fn close_tabs(&mut self, close: tab_ops::Close, cx: &mut Context<Self>) {
        let Some(outcome) = tab_ops::plan(self.tabs.len(), self.active_tab, close) else {
            return;
        };
        if outcome.active_closed && !self.can_leave() {
            cx.notify();
            return;
        }
        let mut slots: Vec<Option<Tab>> = std::mem::take(&mut self.tabs)
            .into_iter()
            .map(Some)
            .collect();
        self.tabs = outcome
            .keep
            .iter()
            .filter_map(|&index| slots.get_mut(index).and_then(Option::take))
            .collect();
        self.active_tab = outcome.active;
        if self.tabs.is_empty() {
            self.tabs.push(Tab::new(Page::Message(String::new())));
            self.active_tab = 0;
            self.load_tab();
            self.open_first_page(false, cx);
        } else if outcome.active_closed && self.load_tab() {
            self.reload_note(cx);
        }
        cx.notify();
    }

    pub(crate) fn next_tab(&mut self, cx: &mut Context<Self>) {
        self.activate_tab(tab_ops::step(self.tabs.len(), self.active_tab, true), cx);
    }

    /// Ctrl+Shift+Tab: the tab before the one shown, the last from the first.
    pub(crate) fn prev_tab(&mut self, cx: &mut Context<Self>) {
        self.activate_tab(tab_ops::step(self.tabs.len(), self.active_tab, false), cx);
    }

    /// The icon of `page` on its tab, the one it has in the sidebar.
    fn page_icon(&self, page: &Page) -> icons::Tinted {
        let icon = match page {
            Page::Feature(name) => {
                let feature = self.features.as_ref().and_then(|view| view.feature(name));
                return icons::feature_icon(feature.map_or("", |feature| feature.icon.as_str()));
            }
            Page::Note { path, .. } => match ready::stem(path) {
                WIKI_MAP => icons::MAP,
                "_index" => icons::OVERVIEW,
                _ => icons::NOTE,
            },
            Page::Home | Page::Features | Page::Message(_) | Page::Notice(_) => icons::HOME,
            Page::Generated { .. } => icons::FILE,
            Page::Review { .. } => icons::REVIEW,
            Page::Graph => icons::GRAPH,
            Page::Waiting => icons::WAITING,
            Page::Settings(_) => icons::SETTINGS,
        };
        icons::Tinted::of(icon)
    }

    /// The row of tabs under the toolbar.
    pub(crate) fn tab_bar(&self, cx: &mut Context<Self>) -> Div {
        let closable = self.tabs.len() > 1;
        let tabs = (0..self.tabs.len()).map(|index| {
            let page = if index == self.active_tab {
                &self.page
            } else {
                &self.tabs[index].page
            };
            let title = match page {
                Page::Features => self.project_name(),
                page => page_title(page),
            };
            let close = closable.then(|| {
                // The row of tabs is one tab stop; Ctrl+W closes from the
                // keyboard.
                IconButton::new(("close-tab", index), icons::CLOSE)
                    .tab_stop(false)
                    .tooltip("Close tab (Ctrl+W)")
                    .small()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.close_tabs(tab_ops::Close::One(index), cx);
                    }))
            });
            let icon = self.page_icon(page);
            let tint = icon.tint(cx).unwrap_or(cx.theme().muted_foreground);
            // `gpui-mui`'s tab has no place before its label, so the label
            // is drawn behind the icon, in what comes after an empty one.
            TabItem::new("").key(self.tabs[index].key).suffix(
                h_flex()
                    .gap(px(TAB_GAP))
                    .ml(px(-TAB_GAP))
                    .child(
                        Icon::new(icon.icon)
                            .with_size(px(TAB_ICON))
                            .text_color(tint),
                    )
                    .child(div().max_w(px(TAB_LABEL_MAX)).truncate().child(title))
                    .children(close),
            )
        });
        let tabs: Vec<TabItem> = tabs.collect();
        let (view, pressed) = (cx.entity().downgrade(), cx.entity().downgrade());
        h_flex()
            .w_full()
            .px_3()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(cx.theme().background, cx)))
            .child(
                div().flex_1().min_w_0().overflow_hidden().child(
                    Tabs::new("tabs")
                        .tabs(tabs)
                        .selected(self.active_tab)
                        .on_select(move |index, _, cx| {
                            _ = view.update(cx, |this, cx| this.activate_tab(index, cx));
                        })
                        .on_secondary(move |index, button, at, window, cx| {
                            _ = pressed.update(cx, |this, cx| {
                                this.tab_secondary(index, button, at, window, cx)
                            });
                        }),
                ),
            )
            .child(
                IconButton::new("new-tab", icons::NEW_TAB)
                    .tint(icons::tint(icons::NEW_TAB, cx))
                    .tooltip("New tab (Ctrl+T)")
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.new_tab(cx))),
            )
    }
}

/// Whether the focus must go back to the app's view before a frame: Home is
/// not on show and its search field, which only Home draws, still has it.
pub(crate) fn focus_leaves_home(on_home: bool, home_search_focused: bool) -> bool {
    !on_home && home_search_focused
}

/// Home on its way to be ready to type in: its search field takes the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HomeOpening {
    /// Home was opened and no frame of it drawn yet.
    Asked,
    /// Home shows no search field yet: a start opens Home before the projects
    /// are read. The field takes the focus when it comes, unless something
    /// else took it from the app meanwhile.
    Waits,
    /// The field has had its turn, or another page is on show.
    Over,
}

impl HomeOpening {
    /// Whether this frame may move the focus, to the search field or, without
    /// one, to the app: not away from the palette, and later not away from
    /// anything the user turned to while the field was on its way.
    pub(crate) fn moves_focus(self, palette_open: bool, app_has_focus: bool) -> bool {
        match self {
            Self::Asked => !palette_open,
            Self::Waits => app_has_focus,
            Self::Over => false,
        }
    }
}

/// For how many frames what has the focus may stay undrawn. A field takes the
/// focus in the frame that opens it and is drawn a frame or two later: the
/// page is laid out first and drawn by a view of its own, and the sidebar's
/// filter slides in from nothing.
pub(crate) const FRAMES_ADRIFT: u8 = 8;

/// The same for what was drawn until now: one more frame, for a page that is
/// drawn again. A shortcut pressed right after Enter on a link got lost in a
/// longer one.
pub(crate) const FRAMES_LEFT: u8 = 1;

/// What becomes of a focus that was on nothing drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Adrift {
    /// It moved on, or what has it is drawn now.
    Over,
    /// What has it can still be on its way: look again in this many frames.
    Wait(u8),
    /// What had it is gone, and the app's own view takes it.
    ToApp,
}

/// Judge a focus that was on nothing drawn, `frames` before it is given up:
/// whether it is still where it was (`held`) and whether that is drawn now.
pub(crate) fn focus_adrift(held: bool, drawn: bool, frames: u8) -> Adrift {
    if !held || drawn {
        Adrift::Over
    } else {
        frames.checked_sub(1).map_or(Adrift::ToApp, Adrift::Wait)
    }
}

/// Short name for a tab.
pub(crate) fn page_title(page: &Page) -> String {
    match page {
        Page::Message(_) | Page::Notice(_) => "CodeLore".into(),
        Page::Home => "Home".into(),
        Page::Features => "Features".into(),
        Page::Feature(name) => name.clone(),
        Page::Waiting => "Waiting notes".into(),
        Page::Note { path, .. } => note_name(path),
        Page::Generated { title, .. } => title.clone(),
        Page::Review { .. } => "Review".into(),
        Page::Graph => "Graph".into(),
        Page::Settings(_) => "Settings".into(),
    }
}
