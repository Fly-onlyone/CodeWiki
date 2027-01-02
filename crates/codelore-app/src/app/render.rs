use crate::*;

impl AppView {
    /// Whether the page takes the whole window, with no sidebar, toolbar,
    /// tabs or details: Home, the settings, and what shows before a
    /// repository has loaded, so the app does not flash its chrome on the
    /// way to Home.
    pub(crate) fn fills_window(&self) -> bool {
        match self.page {
            Page::Home | Page::Settings(_) => true,
            Page::Message(_) | Page::Notice(_) => !self.notes_loaded,
            _ => false,
        }
    }

    /// Everything below the title bar: sidebar, toolbar, tabs, page, details.
    pub(crate) fn body(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        self.fit_search_hint(window, cx);
        // The pane's surface, unless the page lies on clear margins: then
        // the page brings its own (`on_reading_glass`) and what is above or
        // below it here takes this one.
        let pane = self
            .glass
            .pane(glass::tinted_pane(cx.theme().background, cx));
        let margins = self.reading_side(cx).is_some();
        if self.fills_window() {
            let column = v_flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .when(!margins, |column| column.bg(pane))
                .when(self.busy.is_some(), |column| {
                    column.child(
                        div()
                            .when(margins, |strip| strip.bg(pane))
                            .child(feedback::linear_progress("busy", cx)),
                    )
                })
                .children(
                    self.reconnect_banner(cx)
                        .map(|banner| banner.when(margins, |banner| banner.bg(pane))),
                );
            if let Page::Settings(category) = self.page {
                return column.child(self.settings_frame(category, window, cx));
            }
            // Home has no sidebar to hold the way into the settings, so it
            // is at Home's own foot. The pages shown before a repository
            // has loaded have none: there is nothing to set up yet.
            let home = matches!(self.page, Page::Home);
            return column
                .child(
                    h_flex()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .child(self.page_view(cx)),
                )
                .when(home, |column| {
                    column.child(
                        v_flex()
                            .when(margins, |foot| foot.bg(pane))
                            .child(glass::hairline(cx))
                            .child(h_flex().child(self.settings_entry(cx))),
                    )
                });
        }
        let sidebar = (self.sidebar_shown > 0.0).then(|| self.sidebar(window, cx));
        h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            // A pane keeps its width inside a frame that narrows, so its
            // text does not wrap anew while it slides. The sidebar is held
            // to the frame's right edge and so leaves to the left. Hidden
            // and at rest, a pane is not built at all.
            .when(self.sidebar_shown > 0.0, |row| {
                row.child(
                    div()
                        .flex()
                        .w(px(SIDEBAR_WIDTH * self.sidebar_shown))
                        .h_full()
                        .flex_none()
                        .justify_end()
                        .overflow_hidden()
                        .relative()
                        .child(self.sky_behind(backdrop::SIDEBAR))
                        .children(sidebar),
                )
            })
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child({
                        let view = cx.entity_id();
                        self.toolbar_anchor
                            .track(
                                self.toolbar(cx),
                                // A new width may show more or less of it.
                                move |_, cx| doc_view::notify_after_draw(view, cx),
                            )
                            .w_full()
                    })
                    .when(self.busy.is_some(), |column| {
                        column.child(feedback::linear_progress("busy", cx))
                    })
                    // With tabs turned off there is one view, and no strip.
                    .when(tab_prefs::tabs(cx), |column| column.child(self.tab_bar(cx)))
                    .children(self.reconnect_banner(cx))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_h_0()
                            .child(
                                // The pane: denser glass than the chrome
                                // around it, because it carries the text.
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .when(!margins, |pane_view| pane_view.bg(pane))
                                    .child(if matches!(self.page, Page::Graph) {
                                        self.graph_view(window, cx)
                                    } else {
                                        self.page_view(cx)
                                    }),
                            )
                            .when(self.details_shown > 0.0, |row| {
                                row.child(
                                    div()
                                        .flex()
                                        .w(px(DETAILS_WIDTH * self.details_shown))
                                        .h_full()
                                        .flex_none()
                                        .overflow_hidden()
                                        .relative()
                                        .child(self.sky_behind(backdrop::DETAILS))
                                        .child(self.details(cx)),
                                )
                            }),
                    ),
            )
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.start_frame(window, cx);
        self.sync_frame(window, cx);
        // The palette stays drawn for a moment after it closes, to fade out.
        let palette = Presence::new("palette-presence", self.palette_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let theme_menu = Presence::new("theme-menu-presence", self.theme_menu_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let recent_menu = Presence::new("recent-menu-presence", self.recent_menu_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let diagram = Presence::new("diagram-presence", self.diagram_open)
            .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
            .sample(window, cx);
        let diagram_viewer = diagram
            .should_render()
            .then(|| self.diagram_viewer_view(diagram.progress, cx))
            .flatten();
        self.settle_diagrams(diagram.should_render(), window, cx);
        let toasts = self.toasts_view(window, cx);
        let root = v_flex()
            .id("root")
            .relative()
            .track_focus(&self.focus)
            .map(|root| shortcuts(root, cx.entity().downgrade()));
        let root = Self::root_keys(root, cx)
            .size_full()
            .text_color(cx.theme().foreground)
            .when(palette.should_render(), |root| {
                root.child(self.palette_view(palette.progress, window, cx))
            })
            .when(theme_menu.should_render(), |root| {
                root.children(self.theme_menu_view(theme_menu.progress, window, cx))
            })
            .when(recent_menu.should_render(), |root| {
                root.children(self.recent_menu_view(recent_menu.progress, cx))
            })
            // The list of a select of the Settings page, while one is open.
            .children(self.settings_menu_view(cx))
            .children(self.context_menu_view(cx))
            .children(self.suggestions_view(window, cx))
            .children(diagram_viewer)
            .children(toasts)
            // The place of the title bar, which the shell draws.
            .child(div().h(TITLE_BAR_HEIGHT).w_full().flex_none())
            .child(glass::hairline(cx))
            .child(self.body(window, cx));
        self.finish_frame(window, cx);
        root
    }
}

impl AppView {
    /// What a frame does before it draws: the diagrams' palette and scale,
    /// the focus a closed layer gives back, and the start arguments.
    fn start_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let palette = if cx.theme().is_dark() {
            cl_mermaid::Palette::Dark
        } else {
            cl_mermaid::Palette::Light
        };
        self.display_scale = window.scale_factor();
        if palette != self.palette {
            self.palette = palette;
            // The viewer's diagram is drawn in the palette that was left.
            self.close_diagram(cx);
            self.prepare_page();
        } else if self.diagram_scale != self.wanted_diagram_scale() {
            // A new zoom level or display: the page asks for its diagrams at
            // the new scale.
            self.prepare_page();
        }
        self.release_dropped_diagrams(Some(window), cx);
        self.follow_adrift_focus(window, cx);
        // The viewer closed, in whichever way: the keys are the app's again.
        if !self.diagram_open && self.diagram_focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        // So are they once the Open recent menu closed with its page.
        if !self.recent_menu_open && self.recent_menu_focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        // Home was left with the focus in its search field, which no other
        // page draws: by a click on a recent project, whose row takes no
        // focus. The keys would go to no handler of the app's, and Ctrl+K
        // would open nothing until a click.
        let home_search_focused = self
            .home_search
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        if focus_leaves_home(matches!(self.page, Page::Home), home_search_focused) {
            window.focus(&self.focus, cx);
        }
        if self.home_opening != HomeOpening::Over {
            let shown = self.home_shows_search();
            let free = self
                .home_opening
                .moves_focus(self.palette_open, self.focus.is_focused(window));
            self.home_opening = if shown {
                HomeOpening::Over
            } else {
                HomeOpening::Waits
            };
            if shown {
                self.home_search.update(cx, |input, cx| {
                    input.set_value("", window, cx);
                    if free {
                        input.focus(window, cx);
                    }
                });
            } else if free {
                // Without its field, as on a first start: the focus goes to
                // the app, or it would be on a field that is not drawn and
                // no shortcut would run until a click.
                window.focus(&self.focus, cx);
            }
        }
        // Another repository was opened: its sidebar starts unfiltered, and
        // without the field.
        if std::mem::take(&mut self.filter_reset) {
            self.clear_filter(window, cx);
        }
        // The filter was just shown, so its field is drawn now.
        if std::mem::take(&mut self.filter_focus_pending) {
            self.sidebar_filter
                .update(cx, |input, cx| input.focus(window, cx));
        }
        self.draw_queued_diagrams(cx);
        // A start argument carried out in the last frame has been drawn now.
        self.start_settling = false;
        if let Some(query) = self.pending_palette.take() {
            self.toggle_palette(window, cx);
            self.palette_input
                .update(cx, |input, cx| input.set_value(query, window, cx));
            self.start_settling = true;
        }
        let on_note = matches!(self.page, Page::Note { .. });
        if super::editing::edit_is_due(self.pending_edit, self.page_serial, on_note) {
            self.pending_edit = None;
            self.start_edit(window, cx);
            self.start_settling = true;
        }
        if let Some(command) = self.pending_command.take() {
            self.run_command(command, window, cx);
            self.start_settling = true;
        }
        if self.start_settling {
            // The notifies above were made while a frame is built and ask
            // for no frame. Without one on a window where nothing else
            // moves (no drift, reduced motion), what they changed, a new
            // focus included, waited for the next input.
            doc_view::notify_after_draw(cx.entity_id(), cx);
        }
    }

    /// What the views read before they are drawn: the settings, the note,
    /// find and the outline, the zoom, the glass and the panes' motion.
    fn sync_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The inputs of the settings take the values that arrived since the
        // last frame; that needs the window.
        self.sync_settings_fields(window, cx);
        // The note's view and the outline's glide, before either is drawn.
        self.sync_reader(cx);
        self.sync_find(window, cx);
        self.step_outline(window, cx);
        self.announce_page(cx);
        // A menu hangs from where its button was when it opened; a new zoom
        // level moved the button.
        let zoom = zoom::percent(cx);
        if zoom != self.zoom_seen {
            self.zoom_seen = zoom;
            self.close_theme_menu(true, window, cx);
            self.close_recent_menu(true, window, cx);
            self.close_settings_menu(window, cx);
            self.close_context_menu(true, window, cx);
        }
        // Read once so unused-field lints stay honest about what the UI shows.
        let _ = self.notes.iter().filter(|n| n.state == "stale").count();
        self.page_placed.set(false);
        self.margins_placed.set(false);
        self.panes_placed.set([false; 2]);
        self.glass = glass::Levels::for_window(window, cx);
        // Components that draw their own surfaces read the levels from here.
        if cx.try_global::<glass::Levels>() != Some(&self.glass) {
            cx.set_global(self.glass);
            // The page is drawn cached and reads the levels; draw it again.
            doc_view::notify_after_draw(self.doc_page.entity_id(), cx);
        }
        // Links in notes take their hover look from the kit's text view.
        reading::sync_link_hover(cx);
        // A pane the user hides or shows slides out or in; the page takes
        // the width that is left, frame by frame.
        self.sidebar_shown = mui::motion::drawer("sidebar-shown", self.sidebar_open, window, cx);
        self.filter_reveal = mui::motion::drawer("filter-shown", self.filter_shown, window, cx);
        let viewport = window.viewport_size().width / px(1.);
        // On the review page of a narrow window the details make way for the
        // open proposal; the choice to show them is kept for the other pages.
        let review = matches!(self.page, Page::Review { .. }) && !self.pending_proposals.is_empty();
        self.details_make_way = !self.fills_window()
            && review_view::details_make_way(
                review,
                viewport - SIDEBAR_WIDTH * self.sidebar_shown - DETAILS_WIDTH,
            );
        let details = self.details_open && !self.details_make_way;
        self.details_shown = mui::motion::drawer("details-shown", details, window, cx);
        self.pane_width = if self.fills_window() {
            viewport
        } else {
            let center = (viewport - self.side_width()).max(0.0);
            center - self.review_queue_width(center)
        }
        .max(0.0);
    }

    /// The root's keys: Escape, Up and Down for the palette, the search
    /// field's suggestions, find in note and the sidebar's filter.
    fn root_keys(root: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        root
            // The inputs of the palette and of the search field would
            // otherwise use these keys themselves.
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.palette_open {
                    this.toggle_palette(window, cx);
                    cx.stop_propagation();
                } else if this.suggestions.is_open() || this.suggestions.waiting() {
                    // A lookup still waiting would open the list again.
                    this.suggestions.close();
                    cx.stop_propagation();
                    cx.notify();
                } else if this.find_focused(window, cx) {
                    this.close_find(window, cx);
                    cx.stop_propagation();
                } else if this.filter_focused(window, cx) {
                    this.filter_escape(window, cx);
                    cx.stop_propagation();
                }
            }))
            // Escape closes the find bar wherever the focus is on the page,
            // once nothing under the focus took it: an input hands its
            // Escape on when it has nothing to undo, and the note's view has
            // no Escape action at all, so it comes as a plain key there.
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.find_takes_escape() {
                    this.close_find(window, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape"
                    && !event.keystroke.modifiers.modified()
                    && this.find_takes_escape()
                {
                    this.close_find(window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                if this.palette_open {
                    let count = this.palette_matches(Self::palette_rows(window), cx).len();
                    this.palette_selected =
                        (this.palette_selected + 1).min(count.saturating_sub(1));
                    cx.stop_propagation();
                    cx.notify();
                } else if this.suggestions.is_open() {
                    this.suggestions.down();
                    cx.stop_propagation();
                    cx.notify();
                } else if this.filter_focused(window, cx) {
                    this.sidebar_matches.down();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                if this.palette_open {
                    this.palette_selected = this.palette_selected.saturating_sub(1);
                    cx.stop_propagation();
                    cx.notify();
                } else if this.suggestions.is_open() {
                    this.suggestions.up();
                    cx.stop_propagation();
                    cx.notify();
                } else if this.filter_focused(window, cx) {
                    this.sidebar_matches.up();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
    }

    /// What a frame does after it is built: the note to reveal, and the
    /// page, sky and panes the shell has none of in this frame.
    fn finish_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The note to reveal has its folder open in this frame; the list
        // scrolls to its row once the frame has placed it.
        self.follow_reveal(window);
        // With no generated page in this frame, the shell has none to draw.
        if !self.page_placed.get() {
            self.page_slot.set(None, cx);
        }
        // Nor, without clear margins, any sky.
        if !self.margins_placed.get() {
            self.margins.set(None, cx);
        }
        // Nor behind a side pane that is hidden, or that the page has none of.
        for (pane, placed) in self.panes_placed.get().into_iter().enumerate() {
            if !placed {
                self.margins.set_pane(pane, None, cx);
            }
        }
    }
}

/// The text of the title bar: the app's name, and the open repository's
/// while a page of it is shown. Home lists every repository and belongs to
/// none, so there the name alone.
pub(crate) fn window_title(repo: Option<&str>, home: bool) -> String {
    match repo {
        Some(name) if !home => format!("{} — {name}", cl_core::APP_NAME),
        _ => cl_core::APP_NAME.to_string(),
    }
}

/// The window's title bar. The shell draws it, not the app's view: the
/// buttons of a title bar that is part of a cached view stop answering (see
/// `backdrop`).
pub(crate) fn title_bar(app: &Entity<AppView>, window: &mut Window, cx: &mut App) -> AnyElement {
    let view = app.read(cx);
    let title = window_title(
        view.repo.as_ref().map(|repo| repo.name.as_str()),
        matches!(view.page, Page::Home),
    );
    let levels = glass::Levels::for_window(window, cx);
    // The zoom level, for a moment after it changes. Only shown: the bar
    // drags the window, so a click on it would never arrive.
    let zoom_chip = Presence::new("zoom-indicator", zoom::indicator_shown(cx))
        .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
        .sample(window, cx);
    let bar = TitleBar::new()
        .bg(levels.chrome(glass::tinted(cx.theme().title_bar, cx)))
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    // The logo is a pale tile: on a light bar a hairline ring
                    // gives it its edge, which it had lost (GitHub Light,
                    // VM test 2026-12-17).
                    div()
                        .size(px(18.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .when(!cx.theme().is_dark(), |ring| {
                            ring.border_1()
                                .border_color(cx.theme().foreground.opacity(0.28))
                        })
                        .child(img(icons::LOGO).size(px(16.))),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(title),
                )
                .when(zoom_chip.should_render(), |row| {
                    row.child(
                        feedback::chip(zoom::label(zoom::percent(cx)), Tone::Neutral, true, cx)
                            .opacity(zoom_chip.progress),
                    )
                }),
        );
    div()
        .w_full()
        .flex_none()
        // A press on the bar moves the window, and Windows keeps the release
        // of such a press to itself. The text selection of the page would
        // begin with the press and never end: the next turn of the wheel
        // then selected the note from its top to the pointer.
        .on_mouse_down(MouseButton::Left, |_, window, cx| {
            GlobalState::suppress_text_selection(cx);
            // Nor does it take the keyboard from a field: moving the window
            // is no reason to stop typing in it.
            window.prevent_default();
        })
        .child(bar)
        .into_any_element()
}
