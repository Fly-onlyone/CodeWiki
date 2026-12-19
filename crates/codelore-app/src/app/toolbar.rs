use crate::*;

impl AppView {
    pub(crate) fn toolbar(&self, cx: &mut Context<Self>) -> Div {
        // From the toolbar's width in the last frame, which its content does
        // not change: it is as wide as the room it has.
        let fit = self
            .toolbar_anchor
            .get()
            .map_or(ToolbarFit::Full, |bounds| {
                toolbar_fit(
                    bounds.size.width / px(1.),
                    self.update.available().is_some(),
                    self.editing.is_some(),
                )
            });
        let full = fit == ToolbarFit::Full;
        let bar = h_flex()
            .w_full()
            .gap_1()
            .p_2()
            .items_center()
            .border_b_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(cx.theme().background, cx)));
        let bar = self.toolbar_start(bar, cx);
        let bar = self.toolbar_page(bar, full, cx);
        self.toolbar_end(bar, fit, cx)
    }

    /// The toolbar's start: the sidebar, Home, Back and Open recent, and the
    /// search field.
    fn toolbar_start(&self, bar: Div, cx: &mut Context<Self>) -> Div {
        bar.child(
            IconButton::new("toggle-sidebar", icons::SIDEBAR)
                .tooltip(if self.sidebar_open {
                    "Hide sidebar (Ctrl+B)"
                } else {
                    "Show sidebar (Ctrl+B)"
                })
                .toggled(self.sidebar_open)
                .small()
                .on_click(cx.listener(|this, _, _, cx| this.toggle_pane(Pane::Sidebar, cx))),
        )
        .child(
            IconButton::new("home", icons::HOME)
                .tint(icons::tint(icons::HOME, cx))
                .tooltip("Home")
                .small()
                .disabled(self.backend.is_none())
                .on_click(cx.listener(|this, _, _, cx| this.open_home(cx))),
        )
        .child(
            IconButton::new("back", icons::BACK)
                .tooltip("Back (Alt+Left)")
                .small()
                .disabled(self.history.is_empty())
                .on_click(cx.listener(|this, _, _, cx| this.go_back(cx))),
        )
        .child({
            let view = cx.entity_id();
            let mut button = IconButton::new("open-recent", icons::HISTORY)
                .small()
                .toggled(self.recent_menu_open)
                .disabled(self.backend.is_none())
                .on_click(cx.listener(|this, _, window, cx| this.open_recent_menu(window, cx)));
            // The menu hangs under the button, where the tooltip would
            // lie over its first row while the pointer still rests there.
            if !self.recent_menu_open {
                button = button.tooltip("Open recent");
            }
            self.recent_anchor.track(
                button,
                // An open menu follows its button when the window is resized.
                move |_, cx| doc_view::notify_after_draw(view, cx),
            )
        })
        // Never narrower than its magnifier.
        .child(div().flex_1().min_w(px(44.)).px_1().child({
            let view = cx.entity_id();
            self.suggestions
                .anchor
                .track(
                    TextField::new("search", &self.search).icon(icons::SEARCH),
                    // The open list follows the field when the
                    // window is resized.
                    move |_, cx| doc_view::notify_after_draw(view, cx),
                )
                .w_full()
                // A press on the field that already has the focus shows
                // its list again, as in MUI.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        let text = this.search.read(cx).value().to_string();
                        if !this.suggestions.is_open() && this.suggestions.reopen(&text) {
                            cx.notify();
                        }
                    }),
                )
        }))
    }

    /// What the page on show offers: the busy line, the agent view, Edit,
    /// Save and Discard while a note is edited, and the update.
    fn toolbar_page(&self, bar: Div, full: bool, cx: &mut Context<Self>) -> Div {
        bar.when_some(self.busy.clone(), |this, busy| {
            this.child(
                div()
                    .px_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{busy}…")),
            )
        })
        .when_some(
            match &self.page {
                Page::Note { agent, .. } if self.editing.is_none() => Some(*agent),
                _ => None,
            },
            |this, agent| {
                let icon = if agent { icons::NOTE } else { icons::AGENT };
                let label = if agent { "Whole note" } else { "Agent view" };
                let tooltip = if agent {
                    "Show the whole note, with its pictures"
                } else {
                    "Show the note as a coding agent reads it"
                };
                let click = cx.listener(|this, _, _, cx| this.toggle_agent_view(cx));
                if full {
                    this.child(
                        Button::new("agent-view")
                            .icon(icon)
                            .label(label)
                            .tooltip(tooltip)
                            .small()
                            .on_click(click),
                    )
                } else {
                    this.child(
                        IconButton::new("agent-view", icon)
                            .tooltip(format!("{label}: {tooltip}"))
                            .small()
                            .on_click(click),
                    )
                }
            },
        )
        .when(
            matches!(self.page, Page::Note { agent: false, .. }) && self.editing.is_none(),
            |this| {
                let click = cx.listener(|this, _, window, cx| this.start_edit(window, cx));
                if full {
                    this.child(
                        Button::new("edit")
                            .icon(icons::EDIT)
                            .label("Edit")
                            .small()
                            .on_click(click),
                    )
                } else {
                    this.child(
                        IconButton::new("edit", icons::EDIT)
                            .tooltip("Edit")
                            .small()
                            .on_click(click),
                    )
                }
            },
        )
        .when_some(self.editing.as_ref().map(|e| e.dirty), |this, dirty| {
            let save = cx.listener(|this, _, _, cx| this.save_edit(cx));
            let discard = cx.listener(|this, _, window, cx| this.discard_edit(window, cx));
            let (label, hint) = if dirty {
                ("Discard", "Discard changes")
            } else {
                ("Close editor", "Close editor")
            };
            // Below full the two show their icons, as Agent view and Edit
            // do: with their labels they took the room of the search field,
            // which shrank to its magnifier (992 px window, VM test
            // 2026-12-17).
            if full {
                this.child(
                    Button::new("save")
                        .icon(icons::SAVE)
                        .label("Save")
                        .small()
                        .contained()
                        .disabled(!dirty)
                        .on_click(save),
                )
                .child(
                    Button::new("discard")
                        .icon(icons::CLOSE)
                        .label(label)
                        .small()
                        .on_click(discard),
                )
            } else {
                this.child(
                    IconButton::new("save", icons::SAVE)
                        .tint(dirty.then(|| cx.theme().primary))
                        .tooltip("Save (Ctrl+S)")
                        .small()
                        .disabled(!dirty)
                        .on_click(save),
                )
                .child(
                    IconButton::new("discard", icons::CLOSE)
                        .tooltip(hint)
                        .small()
                        .on_click(discard),
                )
            }
        })
        .when_some(
            self.update.available().map(|r| r.version.to_string()),
            |this, version| {
                this.child(
                    Button::new("update")
                        .icon(icons::UPDATE)
                        .label(if full {
                            format!("Update to {version}")
                        } else {
                            "Update".to_string()
                        })
                        .tooltip("Download it, install it and restart CodeLore")
                        .small()
                        .contained()
                        .disabled(self.busy.is_some())
                        .on_click(cx.listener(|this, _, _, cx| this.install_update(cx))),
                )
            },
        )
    }

    /// The toolbar's end: the commands, the graph and the hotspots where
    /// they fit, the theme, Sync, Review, To explain and the details.
    fn toolbar_end(&self, bar: Div, fit: ToolbarFit, cx: &mut Context<Self>) -> Div {
        let pending = self.pending_proposals.len();
        let full = fit == ToolbarFit::Full;
        bar.child({
            let click = cx.listener(|this, _, window, cx| this.toggle_palette(window, cx));
            if full {
                Button::new("commands")
                    .icon(icons::COMMANDS)
                    .label("Ctrl+K")
                    .tooltip("Commands")
                    .small()
                    .text()
                    .on_click(click)
                    .into_any_element()
            } else {
                IconButton::new("commands", icons::COMMANDS)
                    .tooltip("Commands (Ctrl+K)")
                    .small()
                    .on_click(click)
                    .into_any_element()
            }
        })
        .when(fit != ToolbarFit::Tight, |this| {
            this.child(
                IconButton::new("graph", icons::GRAPH)
                    .tint(icons::tint(icons::GRAPH, cx))
                    .tooltip("Graph")
                    .small()
                    .on_click(cx.listener(|this, _, _, cx| this.open_graph(cx))),
            )
            .child(
                IconButton::new("hotspots", icons::HOTSPOTS)
                    .tint(icons::tint(icons::HOTSPOTS, cx))
                    .tooltip("Hotspots")
                    .small()
                    .disabled(self.repo.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.open_hotspots(cx))),
            )
        })
        .child({
            let view = cx.entity_id();
            let mut button = IconButton::new("theme", icons::THEME)
                .tint(icons::tint(icons::THEME, cx))
                .small()
                .on_click(cx.listener(|this, _, window, cx| this.open_theme_menu(window, cx)));
            // As for Open recent: no tooltip over the menu it opened.
            if !self.theme_menu_open {
                button = button.tooltip(format!("Theme: {}", cx.theme().theme_name()));
            }
            self.theme_anchor.track(
                button,
                // An open menu follows its button when the window is resized.
                move |_, cx| doc_view::notify_after_draw(view, cx),
            )
        })
        .child({
            let disabled = self.busy.is_some() || self.repo.is_none();
            let click = cx.listener(|this, _, _, cx| this.sync(cx));
            if full {
                Button::new("sync")
                    .icon(icons::SYNC)
                    .label("Sync")
                    .small()
                    .disabled(disabled)
                    .on_click(click)
                    .into_any_element()
            } else {
                IconButton::new("sync", icons::SYNC)
                    .tooltip("Sync")
                    .small()
                    .disabled(disabled)
                    .on_click(click)
                    .into_any_element()
            }
        })
        .child({
            // Below full, the count alone, with the name in the tooltip.
            let name = format!("Review ({pending})");
            Button::new("review")
                .icon(icons::REVIEW)
                .label(if full {
                    name.clone()
                } else {
                    pending.to_string()
                })
                .tooltip(name)
                .small()
                .when(pending > 0, |b| b.contained())
                .on_click(cx.listener(|this, _, _, cx| this.open_review(cx)))
        })
        .child({
            let n = live::waiting_count(self.waiting.as_ref());
            let name = format!("To explain ({n})");
            Button::new("to-explain")
                .icon(icons::WAITING)
                .label(if full { name.clone() } else { n.to_string() })
                .tooltip(name)
                .small()
                .on_click(cx.listener(|this, _, _, cx| this.open_waiting(cx)))
        })
        .child(
            IconButton::new("toggle-details", icons::DETAILS)
                .tooltip(if self.details_open {
                    "Hide details (Ctrl+Alt+B)"
                } else {
                    "Show details (Ctrl+Alt+B)"
                })
                // Off while the details make way for a proposal under review:
                // the queue above it says the same counts.
                .toggled(self.details_open && !self.details_make_way)
                .disabled(self.details_make_way)
                .small()
                .on_click(cx.listener(|this, _, _, cx| this.toggle_pane(Pane::Details, cx))),
        )
    }

    /// Fit the search field's placeholder to the field's width in the last
    /// frame. The field takes what the toolbar leaves, and a long hint in a
    /// narrow field was cut ("Searcl" at 125% zoom).
    pub(crate) fn fit_search_hint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bounds) = self.suggestions.anchor.get() else {
            return;
        };
        let hint = search_hint(bounds.size.width / px(1.));
        if hint != self.search_hint {
            self.search_hint = hint;
            self.search
                .update(cx, |state, cx| state.set_placeholder(hint, window, cx));
        }
    }
}

/// How much of the toolbar shows. Its buttons with labels need more room
/// than a window about 1000 px wide leaves it, or one at 125% zoom: they ran
/// past its right edge, and Sync, Review and To explain could not be
/// reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToolbarFit {
    /// Every button with its label.
    Full,
    /// Agent view, Edit, Commands and Sync as icons, with their names in
    /// the tooltip; Review and To explain as an icon and their count.
    Compact,
    /// Compact, without Graph and Hotspots, which the palette also opens.
    Tight,
}

/// The toolbar's fit for a toolbar `width` design units wide; `update` says
/// that the update button is shown, `editing` that Save and Close editor
/// stand for Agent view and Edit: with labels at [`ToolbarFit::Full`], as
/// icons below it, so that Compact takes the same room editing or not. The
/// widths are what a note's toolbar takes, its widest, with room for the
/// search field: a short hint at [`ToolbarFit::Full`], the magnifier alone
/// below it. At 980 a 992 wide window without the sidebar showed every label
/// and left the search field about 90 wide, under the 120 its short hint
/// needs, and less while editing.
pub(crate) fn toolbar_fit(width: f32, update: bool, editing: bool) -> ToolbarFit {
    let (full, compact) = if update { (154.0, 94.0) } else { (0.0, 0.0) };
    let edit = if editing { 20.0 } else { 0.0 };
    if width >= 1030.0 + full + edit {
        ToolbarFit::Full
    } else if width >= 560.0 + compact {
        ToolbarFit::Compact
    } else {
        ToolbarFit::Tight
    }
}

/// The placeholder for a search field `width` design units wide (icon and
/// padding included): the whole hint, a short one, or none, where the
/// magnifier says it alone. Never a hint cut in the middle.
pub(crate) fn search_hint(width: f32) -> &'static str {
    if width >= 270.0 {
        SEARCH_HINT
    } else if width >= 120.0 {
        SEARCH_HINT_SHORT
    } else {
        ""
    }
}
