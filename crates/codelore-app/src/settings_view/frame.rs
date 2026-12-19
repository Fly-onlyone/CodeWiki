//! The frame of the Settings page: its list of categories, the page beside
//! it, the list of an open select, and the way in from the sidebar.

use super::*;

impl AppView {
    /// Open the list of the select that was clicked, or close it when it is
    /// the one that is open.
    pub(super) fn open_settings_menu(
        &mut self,
        request: SelectRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self
            .settings
            .menu
            .as_ref()
            .is_some_and(|menu| menu.path == request.path)
        {
            self.close_settings_menu(window, cx);
            return;
        }
        let highlighted = request
            .options
            .iter()
            .position(|option| option.selected)
            .unwrap_or(0);
        self.settings.menu = Some(OpenMenu {
            path: request.path,
            anchor: request.anchor,
            options: request.options,
            highlighted,
            restore: request.focus,
        });
        window.focus(&self.settings.menu_focus, cx);
        cx.notify();
    }

    pub(crate) fn close_settings_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(menu) = self.settings.menu.take() {
            // Back to the select that opened the list, not to the app's root:
            // the select hears typed letters only while it has the focus.
            window.focus(&menu.restore, cx);
            cx.notify();
        }
    }

    /// The list of the open select, when one is open.
    pub(crate) fn settings_menu_view(&self, cx: &mut Context<Self>) -> Option<Menu> {
        let menu = self.settings.menu.as_ref()?;
        let themes_listed = lists_themes(&menu.options);
        let sections: Vec<MenuSection> = if themes_listed {
            // As the toolbar's theme menu lists them: dark, then light, each
            // with its icon, its colors, and a mark on the one in use. The
            // options are in that order already.
            let active = cx.theme().theme_name().clone();
            let entries = themes::entries(cx);
            [(true, "Dark"), (false, "Light")]
                .into_iter()
                .filter_map(|(dark, label)| {
                    let items: Vec<MenuItem> = menu
                        .options
                        .iter()
                        .filter_map(|option| {
                            let Action::Theme(name) = &option.action else {
                                return None;
                            };
                            let entry = entries.iter().find(|entry| entry.name == *name)?;
                            (entry.dark == dark)
                                .then(|| crate::theme_menu_item(entry, entry.name == active, cx))
                        })
                        .collect();
                    (!items.is_empty()).then(|| MenuSection::new(label).items(items))
                })
                .collect()
        } else {
            let items = menu.options.iter().map(|option| {
                let item = MenuItem::new(option.label.clone()).selected(option.selected);
                match option.icon {
                    Some(icon) => item.icon(icon).tint(doc_view::choice_tint(option, cx)),
                    None => item,
                }
            });
            vec![MenuSection::plain().items(items)]
        };
        let (select, highlight, close) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        Some(
            select::menu(
                "settings-select",
                menu.anchor,
                &self.settings.menu_focus,
                sections,
            )
            .highlighted(menu.highlighted)
            .on_select(move |index, window, cx| {
                _ = select.update(cx, |this, cx| {
                    let action = this
                        .settings
                        .menu
                        .as_ref()
                        .and_then(|menu| menu.options.get(index))
                        .map(|option| option.action.clone());
                    this.close_settings_menu(window, cx);
                    if let Some(action) = action {
                        this.run_action(&action, cx);
                    }
                });
            })
            .on_highlight(move |index, _, cx| {
                _ = highlight.update(cx, |this, cx| {
                    if let Some(menu) = &mut this.settings.menu {
                        menu.highlighted = index;
                        cx.notify();
                    }
                });
            })
            .on_close(move |window, cx| {
                _ = close.update(cx, |this, cx| this.close_settings_menu(window, cx));
            }),
        )
    }

    /// The button that opens the settings, for the foot of the sidebar and
    /// of Home: the settings icon and the word.
    pub(crate) fn settings_entry(&self, cx: &mut Context<Self>) -> Div {
        div().p(px(layout::ENTRY_PADDING)).child(
            ListItemButton::new("open-settings", "Settings")
                .icon(icons::SETTINGS)
                .tint(icons::tint(icons::SETTINGS, cx))
                .on_click(cx.listener(|this, _, _, cx| this.open_settings(None, cx))),
        )
    }

    /// The Settings page: everything below the title bar.
    pub(crate) fn settings_frame(
        &mut self,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let doc = self.settings_doc(category, cx);

        let (act, open) = (cx.entity().downgrade(), cx.entity().downgrade());
        let on_action: doc_view::OnAction = Rc::new(move |action, _, cx| {
            let action = action.clone();
            _ = act.update(cx, |this, cx| this.run_action(&action, cx));
        });
        let controls = Rc::new(Controls {
            fields: self.settings.fields.clone(),
            open_select: self.settings.menu.as_ref().map(|menu| menu.path.clone()),
            on_select: Rc::new(move |request, window, cx| {
                _ = open.update(cx, |this, cx| this.open_settings_menu(request, window, cx));
            }),
        });
        // What a table of the page can be: the window, less the category list
        // and the padding of the pane (and a card's border), never past the
        // pane's measure. A table in a card has a little less than this.
        let room = (window.viewport_size().width / zoom::px(1.)
            - layout::CATEGORY_LIST_WIDTH
            - 2.0 * layout::PANE_PADDING
            - 2.0)
            .clamp(0.0, layout::PANE_MEASURE);
        let page = doc_view::column(
            &doc,
            self.page_serial,
            on_action,
            controls,
            room,
            window,
            cx,
        );

        let categories = self.settings_categories(category, cx);

        let error = self.error.clone();
        let retry = self.settings.error.is_some();
        h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .items_start()
            .child(categories)
            .child(
                div()
                    .id(SharedString::from(format!(
                        "settings-pane:{}",
                        category.slug()
                    )))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scrollbar()
                    // A category starts at its top. The scrollable keeps its
                    // scroll state under its own id, by default the place in
                    // the code it was made at, which every category shares;
                    // the id of the div above is replaced by it.
                    .id(SharedString::from(format!(
                        "settings-scroll:{}",
                        category.slug()
                    )))
                    .child(
                        v_flex()
                            .max_w(px(layout::PANE_MEASURE + 2.0 * layout::PANE_PADDING))
                            .p(px(layout::PANE_PADDING))
                            .gap(px(16.))
                            .when_some(error, |pane, error| {
                                pane.child(feedback::alert(Tone::Error, error, cx))
                            })
                            .child(page)
                            .when(retry, |pane| {
                                pane.child(div().child(
                                    Button::new("settings-reload").label("Try again").on_click(
                                        cx.listener(|this, _, _, cx| this.load_settings(cx)),
                                    ),
                                ))
                            }),
                    ),
            )
    }

    /// The `Doc` of `category`, from what the view holds.
    pub(super) fn settings_doc(
        &self,
        category: Category,
        cx: &mut Context<Self>,
    ) -> crate::doc::Doc {
        let theme = cx.theme().theme_name().to_string();
        let entries = themes::entries(cx);
        // Dark themes first, as in the theme menu.
        let themes: Vec<String> = [true, false]
            .into_iter()
            .flat_map(|dark| {
                entries
                    .iter()
                    .filter(move |entry| entry.dark == dark)
                    .map(|entry| entry.name.to_string())
            })
            .collect();
        let repos: Vec<(String, String)> = self
            .repos
            .iter()
            .map(|repo| (repo.name.clone(), repo.path.clone()))
            .collect();
        let saved_remote = cw_client::saved_remote();
        let env_url = cw_client::env_remote();
        let logs_dir = cw_core::logs::dir().display().to_string();
        let data_dir = cw_core::paths::data_dir().display().to_string();
        let log_level_env = cw_core::logs::level_set_by();
        let level = cw_core::logs::level_name(cw_core::logs::current_level());
        settings_pages::page(
            category,
            &Model {
                theme: &theme,
                themes: &themes,
                motion: motion::current(cx),
                animations_on: !cx.reduce_motion(),
                zoom: zoom::percent(cx),
                settings: self.settings.backend.as_ref(),
                settings_error: self.settings.error.as_deref(),
                notes: &self.settings.notes,
                typing: &self.settings.typing,
                embed_test: &self.settings.embed_test,
                job: self.settings.embed_job.as_ref(),
                embed_models: self.settings.embed_models.as_ref(),
                backend_url: self.backend.as_ref().map(Backend::url),
                origin: self.backend.as_ref().map(Backend::origin),
                env_url: env_url.as_deref(),
                saved_remote: saved_remote.as_ref(),
                connect: self.settings.connect.as_ref(),
                repos: &repos,
                agents_off: &self.settings.agents_off,
                agents_note: self.settings.agents_note.as_deref(),
                update: &self.update,
                auto_update: update::auto_check(),
                autostart: crate::autostart::enabled(),
                open_last: crate::startup::open_last(),
                remember_folders: crate::sidebar_tree::remember(),
                backdrop: crate::backdrop::shown(cx),
                tabs: crate::tab_prefs::tabs(cx),
                new_tab: crate::tab_prefs::new_tab_switch(cx),
                auto_explain: self.settings.auto_explain,
                auto_explain_count: self.settings.auto_explain_count,
                proposal_review: self.settings.proposal_review,
                review_danger_armed: self.settings.review_danger_armed,
                agents_open: self.settings.agents_open,
                agents_close: self.settings.agents_close,
                agents_facts: self.settings.agents_facts,
                log_level: level,
                log_level_env: log_level_env.as_deref(),
                logs_dir: &logs_dir,
                data_dir: &data_dir,
                error_reports: cw_telemetry::reporting(),
                error_reports_on: cw_telemetry::consent(),
            },
        )
    }

    /// The list of categories beside the page, under its header with Back.
    pub(super) fn settings_categories(&self, category: Category, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        v_flex()
            .w(px(layout::CATEGORY_LIST_WIDTH))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(glass::tinted_border(cx))
            .bg(self.glass.chrome(glass::tinted(theme.sidebar, cx)))
            .text_color(theme.sidebar_foreground)
            .child(
                h_flex()
                    .h(px(layout::HEADER_HEIGHT))
                    .px(px(layout::CATEGORY_LIST_PADDING))
                    .gap(px(4.))
                    .items_center()
                    .child(
                        IconButton::new("settings-back", icons::BACK)
                            .tooltip("Back (Alt+Left)")
                            .on_click(cx.listener(|this, _, _, cx| this.leave_settings(cx))),
                    )
                    .child(surfaces::text(Variant::H4, "Settings")),
            )
            .child(
                div()
                    .id("settings-categories")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .px(px(layout::CATEGORY_LIST_PADDING))
                            .pb(px(layout::CATEGORY_LIST_PADDING))
                            .children(Category::ALL.into_iter().map(|item| {
                                ListItemButton::new(
                                    SharedString::from(format!("settings:{}", item.slug())),
                                    item.label(),
                                )
                                .icon(item.icon())
                                .tint(icons::tint(item.icon(), cx))
                                .selected(item == category)
                                .on_click(cx.listener(
                                    move |this, _, _, cx| this.show_settings_category(item, cx),
                                ))
                            })),
                    ),
            )
    }
}
