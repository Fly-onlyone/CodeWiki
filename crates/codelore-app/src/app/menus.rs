use crate::*;

impl AppView {
    /// Open the theme menu under the toolbar's theme button, with the theme
    /// in use highlighted, or close it when it is open.
    pub(crate) fn open_theme_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.theme_menu_open {
            self.close_theme_menu(true, window, cx);
            return;
        }
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        self.close_recent_menu(false, window, cx);
        let active = cx.theme().theme_name().clone();
        self.theme_menu_highlight = themes::entries(cx)
            .iter()
            .position(|entry| entry.name == active)
            .unwrap_or(0);
        self.theme_menu_open = true;
        window.focus(&self.theme_menu_focus, cx);
        cx.notify();
    }

    /// Open the toolbar's Open recent menu, or close it when it is open.
    pub(crate) fn open_recent_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.recent_menu_open {
            self.close_recent_menu(true, window, cx);
            return;
        }
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        self.close_theme_menu(false, window, cx);
        self.recent_menu_highlight = 0;
        self.recent_menu_open = true;
        window.focus(&self.recent_menu_focus, cx);
        cx.notify();
    }

    /// Close the Open recent menu. `restore_focus` is false when the focus
    /// has already gone where it should be.
    pub(crate) fn close_recent_menu(
        &mut self,
        restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.recent_menu_open {
            return;
        }
        self.recent_menu_open = false;
        if restore_focus {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The projects the Open recent menu lists, by id and label.
    pub(crate) fn recent_menu_rows(&self) -> Vec<(String, String)> {
        recent_menu_entries(
            &self.recent,
            &self.repos,
            self.repo.as_ref().map(|repo| repo.id.as_str()),
        )
    }

    /// Close the theme menu. `restore_focus` is false when the focus has
    /// already gone where it should be.
    pub(crate) fn close_theme_menu(
        &mut self,
        restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.theme_menu_open {
            return;
        }
        self.theme_menu_open = false;
        if restore_focus {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// The rows of the menu a right-click on `target` opens, each with what
    /// it does and its icon.
    pub(crate) fn context_items(
        &self,
        target: &MenuTarget,
        cx: &App,
    ) -> Vec<(ContextCommand, &'static str, icons::Glyph)> {
        let mut items = Vec::new();
        match target {
            MenuTarget::Tab(index) => {
                items.extend(
                    tab_ops::offered(self.tabs.len(), *index)
                        .into_iter()
                        .map(|close| (ContextCommand::Close(close), close.label(), icons::CLOSE)),
                );
                if let Some(Page::Note { path, .. }) = self.tab_page(*index) {
                    items.push((
                        ContextCommand::Reveal(path.clone()),
                        "Reveal in sidebar",
                        icons::SIDEBAR,
                    ));
                    if self.note_file(path).is_some() {
                        items.push((
                            ContextCommand::CopyPath(path.clone()),
                            "Copy note path",
                            icons::COPY,
                        ));
                    }
                }
            }
            MenuTarget::Note(path) => {
                if tab_prefs::tabs(cx) {
                    items.push((
                        ContextCommand::OpenInNewTab(path.clone()),
                        "Open in new tab",
                        icons::EXTERNAL,
                    ));
                }
                if self.note_file(path).is_some() {
                    items.push((
                        ContextCommand::CopyPath(path.clone()),
                        "Copy note path",
                        icons::COPY,
                    ));
                }
            }
            MenuTarget::Folder { folder, backstage } => {
                let (label, icon) = if *backstage {
                    ("Move to Code", icons::FOLDER)
                } else {
                    ("Move to Behind The Scenes", icons::BACKSTAGE)
                };
                let place = ContextCommand::Place {
                    folder: folder.clone(),
                    behind: !backstage,
                };
                items.push((place, label, icon));
            }
        }
        items
    }

    /// Open the menu of a tab or of a sidebar note at the pointer. A target
    /// with nothing to offer opens none.
    pub(crate) fn open_context_menu(
        &mut self,
        target: MenuTarget,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_theme_menu(false, window, cx);
        if self.palette_open {
            self.toggle_palette(window, cx);
        }
        if self.context_items(&target, cx).is_empty() {
            self.close_context_menu(true, window, cx);
            return;
        }
        self.context_menu = Some(ContextMenu {
            target,
            at,
            highlight: 0,
        });
        window.focus(&self.context_menu_focus, cx);
        cx.notify();
    }

    /// Close the right-click menu. `restore_focus` is false when the focus
    /// has already gone where it should be.
    pub(crate) fn close_context_menu(
        &mut self,
        restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.context_menu.take().is_none() {
            return;
        }
        if restore_focus {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    pub(crate) fn run_context_command(
        &mut self,
        command: ContextCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_context_menu(true, window, cx);
        match command {
            ContextCommand::Close(close) => self.close_tabs(close, cx),
            ContextCommand::OpenInNewTab(path) => self.open_note_for_user(path, true, cx),
            ContextCommand::Reveal(path) => self.reveal_note(path, window, cx),
            ContextCommand::CopyPath(path) => {
                if let Some(file) = self.note_file(&path) {
                    let file = cl_core::paths::strip_verbatim(&file);
                    let file = file.to_string_lossy().into_owned();
                    cx.write_to_clipboard(ClipboardItem::new_string(file));
                }
            }
            ContextCommand::Place { folder, behind } => self.place_folder(folder, behind, cx),
        }
    }

    /// Move the folder `folder` of the vault behind the scenes, or back to
    /// the code: for everybody who reads this wiki, since the choice is kept
    /// in it.
    fn place_folder(&mut self, folder: String, behind: bool, cx: &mut Context<Self>) {
        let Some(id) = self.repo.as_ref().map(|repo| repo.id.clone()) else {
            return;
        };
        let rev = self.backend_status.notes_rev;
        let open = id.clone();
        self.settings_request(
            cx,
            move |b| {
                b.put(
                    &format!("/v1/repos/{id}/backstage"),
                    &json!({ "folder": folder, "behind": behind }),
                )?;
                load_list(b, &id)
            },
            move |this, result, cx| match result {
                // Unless another repository was opened meanwhile.
                Ok(listed) if this.repo.as_ref().is_some_and(|repo| repo.id == open) => {
                    this.take_read_list(listed, rev, cx);
                }
                Ok(_) => {}
                Err(error) => this.error = Some(format!("Could not move the folder: {error}")),
            },
        );
    }

    /// A press of the right button on a folder's row of the sidebar: its
    /// menu.
    pub(crate) fn folder_secondary(
        &mut self,
        (folder, backstage): (String, bool),
        button: MouseButton,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if button == MouseButton::Right {
            let target = MenuTarget::Folder { folder, backstage };
            self.open_context_menu(target, at, window, cx);
        }
    }

    /// A press of the right or the middle button on the sidebar's row of
    /// the note at `path`: its menu, or the note in a new tab.
    pub(crate) fn note_secondary(
        &mut self,
        path: String,
        button: MouseButton,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            MouseButton::Right => self.open_context_menu(MenuTarget::Note(path), at, window, cx),
            MouseButton::Middle if tab_prefs::tabs(cx) => self.open_note_for_user(path, true, cx),
            _ => {}
        }
    }

    /// A press of the right or the middle button on the tab at `index`: its
    /// menu, or the tab closed.
    pub(crate) fn tab_secondary(
        &mut self,
        index: usize,
        button: MouseButton,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            MouseButton::Right => self.open_context_menu(MenuTarget::Tab(index), at, window, cx),
            MouseButton::Middle => self.close_tabs(tab_ops::Close::One(index), cx),
            _ => {}
        }
    }

    /// Show the note at `path` in the sidebar: open the sidebar and the
    /// note's folder in the view it has, and scroll the list to it. A filter
    /// that holds text is emptied first, since it may hide the note.
    pub(crate) fn reveal_note(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.sidebar_open {
            self.toggle_pane(Pane::Sidebar, cx);
        }
        if !self.sidebar_filter.read(cx).value().is_empty() {
            self.clear_filter(window, cx);
        }
        if self.open_folders_to(&path) {
            self.save_folders();
        }
        self.follow_row(path);
        cx.notify();
    }

    /// Bring `row` of the sidebar into view from the next frame on: the note
    /// at this vault path, or the folder with this id.
    pub(crate) fn follow_row(&mut self, row: String) {
        self.reveal = Some(Reveal {
            row,
            placed: list::Placed::default(),
            until: std::time::Instant::now() + REVEAL_FOLLOW + mui::motion::scaled(REVEAL_FOLLOW),
        });
    }

    /// Scroll the sidebar to the row being revealed, in the next frame,
    /// once the row has been drawn; and again in each frame while its folder
    /// opens, which moves it.
    pub(crate) fn follow_reveal(&mut self, window: &mut Window) {
        let Some(reveal) = &self.reveal else {
            return;
        };
        if std::time::Instant::now() > reveal.until {
            self.reveal = None;
            return;
        }
        self.scroll_to_row(reveal.placed.clone(), window);
    }

    /// Scroll the sidebar to where `row` is once the next frame has drawn it.
    pub(crate) fn scroll_to_row(&self, row: list::Placed, window: &Window) {
        let handle = self.sidebar_scroll.clone();
        window.on_next_frame(move |window, _| {
            if let Some(row) = row.get() {
                handle.set_offset(list::offset_to_show(handle.offset(), handle.bounds(), row));
            }
            // Nothing else asks for this frame: without it GPUI would skip
            // it, and the list would show its old place.
            window.refresh();
        });
    }

    /// The open right-click menu.
    pub(crate) fn context_menu_view(&self, cx: &mut Context<Self>) -> Option<Menu> {
        let menu = self.context_menu.as_ref()?;
        let items = self.context_items(&menu.target, cx);
        let anchor = Bounds::new(menu.at, size(px(0.), px(0.)));
        let rows: Vec<MenuItem> = items
            .iter()
            .map(|(_, label, icon)| MenuItem::new(*label).icon(*icon))
            .collect();
        let commands: Vec<ContextCommand> =
            items.into_iter().map(|(command, _, _)| command).collect();
        let (select, highlight, close) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        Some(
            Menu::new("context-menu", anchor, &self.context_menu_focus)
                .width(CONTEXT_MENU_WIDTH)
                .align(mui::menu::Align::Start)
                .highlighted(menu.highlight)
                .section(MenuSection::plain().items(rows))
                .on_select(move |index, window, cx| {
                    if let Some(command) = commands.get(index).cloned() {
                        _ = select
                            .update(cx, |this, cx| this.run_context_command(command, window, cx));
                    }
                })
                .on_highlight(move |index, _, cx| {
                    _ = highlight.update(cx, |this, cx| {
                        if let Some(menu) = this.context_menu.as_mut() {
                            menu.highlight = index;
                            cx.notify();
                        }
                    });
                })
                .on_close(move |window, cx| {
                    _ = close.update(cx, |this, cx| this.close_context_menu(true, window, cx));
                }),
        )
    }

    /// The theme menu, hung under the toolbar's theme button. `shown` runs
    /// from 0 to 1 as for the palette. `None` until the button has been
    /// drawn once, which tells where it is.
    ///
    /// A page that fills the window has no toolbar; the palette can still
    /// ask for the menu there, and it then hangs from the window's top right
    /// corner, under the title bar.
    pub(crate) fn theme_menu_view(
        &self,
        shown: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Menu> {
        let anchor = if self.fills_window() {
            let right = window.viewport_size().width - px(MENU_CORNER_GAP);
            Bounds::new(
                point(right, TITLE_BAR_HEIGHT + px(MENU_CORNER_GAP)),
                size(px(0.), px(0.)),
            )
        } else {
            self.theme_anchor.get()?
        };
        let active = cx.theme().theme_name().clone();
        let entries = themes::entries(cx);
        let mut menu = Menu::new("theme-menu", anchor, &self.theme_menu_focus)
            .width(THEME_MENU_WIDTH)
            .highlighted(self.theme_menu_highlight)
            .open(self.theme_menu_open)
            .shown(shown);
        for (dark, label) in [(true, "Dark"), (false, "Light")] {
            let items: Vec<MenuItem> = entries
                .iter()
                .filter(|entry| entry.dark == dark)
                .map(|entry| theme_menu_item(entry, entry.name == active, cx))
                .collect();
            if !items.is_empty() {
                menu = menu.section(MenuSection::new(label).items(items));
            }
        }
        let (select, highlight, close) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        Some(
            menu.on_select(move |index, _, cx| {
                _ = select.update(cx, |this, cx| {
                    this.theme_menu_highlight = index;
                    let name = themes::entries(cx).get(index).map(|e| e.name.clone());
                    if let Some(name) = name {
                        this.select_theme(&name, cx);
                    }
                });
            })
            .on_highlight(move |index, _, cx| {
                _ = highlight.update(cx, |this, cx| {
                    this.theme_menu_highlight = index;
                    cx.notify();
                });
            })
            .on_close(move |window, cx| {
                _ = close.update(cx, |this, cx| this.close_theme_menu(true, window, cx));
            }),
        )
    }

    /// The Open recent menu under its toolbar button: the projects opened
    /// before, then a way to open a folder. `None` with no toolbar to hang
    /// from.
    pub(crate) fn recent_menu_view(&self, shown: f32, cx: &mut Context<Self>) -> Option<Menu> {
        if self.fills_window() {
            return None;
        }
        let anchor = self.recent_anchor.get()?;
        let rows = self.recent_menu_rows();
        let projects = rows
            .iter()
            .map(|(_, label)| MenuItem::new(label.clone()).icon(icons::REPOSITORY));
        let folder = MenuItem::new("Open folder…")
            .icon(icons::FOLDER)
            .tint(icons::tint(icons::FOLDER, cx));
        let mut menu = Menu::new("recent-menu", anchor, &self.recent_menu_focus)
            .width(RECENT_MENU_WIDTH)
            .align(mui::menu::Align::Start)
            .highlighted(self.recent_menu_highlight)
            .open(self.recent_menu_open)
            .shown(shown);
        if !rows.is_empty() {
            menu = menu.section(MenuSection::plain().items(projects));
        }
        menu = menu.section(MenuSection::plain().items([folder]));
        let (select, highlight, close) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        Some(
            menu.on_select(move |index, window, cx| {
                _ = select.update(cx, |this, cx| {
                    let rows = this.recent_menu_rows();
                    this.close_recent_menu(true, window, cx);
                    match rows.get(index) {
                        Some((id, _)) => this.open_repo(id, cx),
                        None => this.run_action(&Action::OpenFolder, cx),
                    }
                });
            })
            .on_highlight(move |index, _, cx| {
                _ = highlight.update(cx, |this, cx| {
                    this.recent_menu_highlight = index;
                    cx.notify();
                });
            })
            .on_close(move |window, cx| {
                _ = close.update(cx, |this, cx| this.close_recent_menu(true, window, cx));
            }),
        )
    }
}

/// A theme as a row of a menu: its icon in a color of its own, its name, a
/// sample of its four colors, and a mark on the one in use. The toolbar's
/// theme menu and the theme select of the settings list themes with it, so
/// that a theme looks the same in both.
/// What the toolbar's Open recent menu lists: the registered repositories of
/// `recent`, newest first, by id and label, without the open one `current`,
/// and at most as many as the tray's Recent menu.
pub(crate) fn recent_menu_entries(
    recent: &[String],
    repos: &[Repo],
    current: Option<&str>,
) -> Vec<(String, String)> {
    recent
        .iter()
        .filter_map(|path| repos.iter().find(|repo| &repo.path == path))
        .filter(|repo| current != Some(repo.id.as_str()))
        .take(tray::RECENT_ROWS)
        .map(|repo| (repo.id.clone(), tray::recent_label(&repo.path)))
        .collect()
}

pub(crate) fn theme_menu_item(entry: &themes::Entry, in_use: bool, cx: &App) -> MenuItem {
    let mark = cx.theme().primary;
    MenuItem::new(entry.name.clone())
        .icon(icons::for_theme(&entry.name))
        .tint(Some(themes::glyph_tint(entry.swatches[1], cx)))
        .selected(in_use)
        .trailing(
            h_flex()
                .flex_shrink_0()
                .gap_2()
                .items_center()
                .child(feedback::dots(entry.swatches, cx))
                .child(div().size(px(THEME_MARK)).when(in_use, |slot| {
                    slot.child(
                        Icon::new(icons::CHECK)
                            .with_size(px(THEME_MARK))
                            .text_color(mark),
                    )
                })),
        )
}
