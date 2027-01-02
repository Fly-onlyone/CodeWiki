use crate::*;

/// What `AppView::new` makes before the view itself: the page view, the
/// inputs, the focus of the menus, the panes as they were left, the
/// settings' state, and the subscriptions that go with them.
struct Parts {
    doc_page: Entity<doc_view::DocPage>,
    search: Entity<InputState>,
    home_search: Entity<InputState>,
    home_search_slot: Rc<doc_view::SearchSlot>,
    sidebar_filter: Entity<InputState>,
    find_input: Entity<InputState>,
    palette_input: Entity<InputState>,
    recent_menu_focus: FocusHandle,
    theme_menu_focus: FocusHandle,
    context_menu_focus: FocusHandle,
    sidebar_open: bool,
    details_open: bool,
    settings: settings_view::State,
    subscriptions: Vec<Subscription>,
}

impl AppView {
    pub(crate) fn new(
        page_slot: Rc<doc_view::PageSlot>,
        events: (async_channel::Sender<Event>, async_channel::Receiver<Event>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (parts, settings_subscriptions) = Self::parts(window, cx);
        let mut this = Self::assemble(parts, page_slot, events.0.clone(), window, cx);
        let (to_app, events) = events;
        if let Some(hwnd) = this.hwnd {
            win32::keep_drawing(hwnd);
        }
        this._subscriptions.extend(settings_subscriptions);
        this._subscriptions.extend(Self::watch_idle(window, cx));
        this._subscriptions
            .push(cx.on_focus_lost(window, Self::focus_lost));
        this.connect(cx);
        this.start_updates(cx);
        this.start_tray(to_app, window);
        this.start_status_poll(cx);
        this.listen(events, window, cx);
        this
    }

    /// Tell `efficiency` what the window does, and catch up on what was put
    /// off while the app was idle once it wakes.
    fn watch_idle(window: &mut Window, cx: &mut Context<Self>) -> [Subscription; 3] {
        efficiency::init(
            window.visibility().is_visible(),
            window.is_window_active(),
            cx,
        );
        [
            cx.observe_window_activation(window, |this, window, cx| {
                efficiency::activation(window.is_window_active(), cx);
                if window.is_window_active() {
                    this.keep_window_on_screen(window, cx);
                }
            }),
            cx.observe_window_visibility(window, |_, visibility, _, cx| {
                efficiency::visibility(visibility.is_visible(), cx);
            }),
            efficiency::observe(cx, |this, cx| {
                if !efficiency::is_idle(cx) {
                    this.take_notes_rev(cx);
                }
            }),
        ]
    }

    /// The parts of a new view, made in the order the view always made
    /// them, and the settings' subscriptions apart.
    fn parts(window: &mut Window, cx: &mut Context<Self>) -> (Parts, Vec<Subscription>) {
        // What a link, row or button of a generated page asks for comes back
        // here.
        let view = cx.entity().downgrade();
        let on_action: doc_view::OnAction = Rc::new(move |action, window, cx| {
            let action = action.clone();
            let new_tab = window.modifiers().control;
            _ = view.update(cx, |this, cx| this.run_action_with(&action, new_tab, cx));
        });
        let app = cx.entity().downgrade();
        let doc_page = cx.new(|_| {
            doc_view::DocPage::new(on_action, Rc::new(move |el| shortcuts(el, app.clone())))
        });
        let (search, subscription, home_search, home_subscription, home_search_slot) =
            Self::search_inputs(window, cx);
        // The sidebar's filter works on the notes in memory, at once.
        let sidebar_filter = cx.new(|cx| InputState::new(window, cx).placeholder(FILTER_HINT));
        let filter_subscription = cx.subscribe_in(
            &sidebar_filter,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let text = input.read(cx).value().to_string();
                    this.filter_notes(&text, None, cx);
                }
                InputEvent::PressEnter { .. } => this.open_filtered(cx),
                // The focus went elsewhere, by a key or a view that takes it.
                // A switch to another window is no leaving: the field still
                // has the focus when the window comes back. Nor is the
                // palette, which gives the focus back when it closes.
                InputEvent::Blur
                    if window.is_window_active() && !this.palette_came_from_filter(cx) =>
                {
                    this.fold_filter(window, cx);
                }
                _ => {}
            },
        );
        // Find in note searches the note's view as it is typed in.
        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder(FIND_HINT));
        let find_subscription = cx.subscribe_in(
            &find_input,
            window,
            |this, _, event: &InputEvent, _, cx| match event {
                InputEvent::Change => this.refresh_find(cx),
                InputEvent::PressEnter { shift, .. } => this.find_step(!*shift, cx),
                _ => {}
            },
        );
        let recent_menu_focus = cx.focus_handle();
        let recent_menu_blur = cx.on_blur(&recent_menu_focus, window, |this, window, cx| {
            this.close_recent_menu(false, window, cx);
        });
        let palette_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Type a note name or a command…"));
        let palette_subscription = cx.subscribe_in(
            &palette_input,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    this.palette_selected = 0;
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.run_selected(window, cx),
                _ => {}
            },
        );
        // The glass depends on the system mode as well as on the theme.
        let appearance = cx.observe_window_appearance(window, |_, _, cx| cx.notify());
        // Tab moves the focus on from the theme menu, which then closes.
        let theme_menu_focus = cx.focus_handle();
        let theme_menu_blur = cx.on_blur(&theme_menu_focus, window, |this, window, cx| {
            this.close_theme_menu(false, window, cx);
        });
        // And from a right-click menu, which closes too.
        let context_menu_focus = cx.focus_handle();
        let context_menu_blur = cx.on_blur(&context_menu_focus, window, |this, window, cx| {
            this.close_context_menu(false, window, cx);
        });
        // Whatever changes in the app may change what the tray says of it.
        let tray_follows = cx.observe_self(|this, _| this.refresh_tray());
        let sidebar_open = panes::load(Pane::Sidebar);
        let details_open = panes::load(Pane::Details);
        let (settings, settings_subscriptions) = settings_view::State::new(window, cx);
        let parts = Parts {
            doc_page,
            search,
            home_search,
            home_search_slot,
            sidebar_filter,
            find_input,
            palette_input,
            recent_menu_focus,
            theme_menu_focus,
            context_menu_focus,
            sidebar_open,
            details_open,
            settings,
            subscriptions: vec![
                subscription,
                home_subscription,
                filter_subscription,
                find_subscription,
                palette_subscription,
                appearance,
                theme_menu_blur,
                recent_menu_blur,
                context_menu_blur,
                tray_follows,
            ],
        };
        (parts, settings_subscriptions)
    }

    /// The toolbar's search field and Home's, with their subscriptions,
    /// and the slot through which Home's page hands its keys to the view.
    #[allow(clippy::type_complexity)]
    fn search_inputs(
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (
        Entity<InputState>,
        Subscription,
        Entity<InputState>,
        Subscription,
        Rc<doc_view::SearchSlot>,
    ) {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_HINT));
        let subscription =
            cx.subscribe_in(&search, window, |this, input, event: &InputEvent, _, cx| {
                let text = input.read(cx).value().to_string();
                match event {
                    InputEvent::Change => this.suggest(text, cx),
                    // The highlighted suggestion, or every hit of the text.
                    InputEvent::PressEnter { .. } => {
                        let chosen = this.suggestions.chosen().map(|hit| hit.action.clone());
                        this.suggestions.close();
                        match chosen {
                            Some(action) => this.run_action(&action, cx),
                            None => this.run_search(text, cx),
                        }
                        cx.notify();
                    }
                    InputEvent::Focus => {
                        if this.suggestions.reopen(&text) {
                            cx.notify();
                        }
                    }
                    // A lookup still waiting is dropped too: its answer
                    // would open the list over the page.
                    InputEvent::Blur => {
                        let open = this.suggestions.is_open();
                        this.suggestions.blur();
                        if open {
                            cx.notify();
                        }
                    }
                }
            });
        // Home's search filters the recent list at once: it is in memory.
        let home_search = cx.new(|cx| InputState::new(window, cx).placeholder(HOME_SEARCH_HINT));
        let home_subscription = cx.subscribe_in(
            &home_search,
            window,
            |this, input, event: &InputEvent, _, cx| match event {
                InputEvent::Change => this.filter_recent(cx),
                // The highlighted project, or the first one found.
                InputEvent::PressEnter { .. } => {
                    let text = input.read(cx).value().to_string();
                    this.open_highlighted_recent(&text, cx);
                }
                InputEvent::Focus | InputEvent::Blur => {}
            },
        );
        let keys = cx.entity().downgrade();
        let home_search_slot = Rc::new(doc_view::SearchSlot {
            input: home_search.clone(),
            on_key: Rc::new(move |key, window, cx| {
                keys.update(cx, |this, cx| this.home_search_key(key, window, cx))
                    .unwrap_or(false)
            }),
        });
        (
            search,
            subscription,
            home_search,
            home_subscription,
            home_search_slot,
        )
    }

    /// The view itself, from its parts.
    fn assemble(
        parts: Parts,
        page_slot: Rc<doc_view::PageSlot>,
        to_app: async_channel::Sender<Event>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            backend: None,
            repos: Vec::new(),
            repo: None,
            notes: Vec::new(),
            notes_loaded: false,
            pending_proposals: Vec::new(),
            review: review::State::default(),
            recent: startup::recent(),
            missing: Vec::new(),
            kept: std::collections::HashMap::new(),
            page: Page::Message(String::new()),
            history: Vec::new(),
            tabs: vec![Tab::new(Page::Message(String::new()))],
            active_tab: 0,
            palette_open: false,
            palette_input: parts.palette_input,
            palette_selected: 0,
            pending_palette: None,
            pending_command: None,
            pending_edit: None,
            start_settling: false,
            requested_view: startup::launch().view.clone(),
            asked: Some(ready::label(
                startup::launch().view.as_deref().unwrap_or_default(),
            )),
            pending_request: None,
            tray: None,
            backend_status: status::Backend::default(),
            backend_silent: false,
            connection: connection::Supervisor::default(),
            toasts: toasts::Toasts::default(),
            hwnd: win32::hwnd(window),
            identity_set: false,
            identity_registered: false,
            own_notifier: None,
            to_app,
            waiting: None,
            rev_seen: None,
            list_rev: None,
            waiting_task: None,
            auto_explain: read_auto_explain(),
            focus: cx.focus_handle(),
            focus_adrift: None,
            palette_return: None,
            focus_drawn: None,
            theme_menu_open: false,
            theme_menu_highlight: 0,
            theme_menu_focus: parts.theme_menu_focus,
            theme_anchor: AnchorBounds::default(),
            toolbar_anchor: AnchorBounds::default(),
            context_menu: None,
            context_menu_focus: parts.context_menu_focus,
            sidebar_scroll: ScrollHandle::new(),
            sidebar_focus: Default::default(),
            reveal: None,
            features: None,
            sidebar_chosen: features::Sidebar::chosen(),
            folders: sidebar_tree::Tree::default(),
            shown_note: None,
            filter_reset: false,
            filter_shown: false,
            filter_reveal: 0.0,
            filter_focus_pending: false,
            filter_press_out: false,
            sidebar_filter: parts.sidebar_filter,
            sidebar_matches: suggest::Suggestions::default(),
            find_open: false,
            find_input: parts.find_input,
            finder: find::Finder::default(),
            find_seen: None,
            find_spaced: None,
            editing: None,
            reader: None,
            outline_jump: None,
            outline_lit: std::cell::Cell::new(None),
            details_scroll: ScrollHandle::new(),
            busy: Some("Connecting".into()),
            runs: Runs::default(),
            error: None,
            update: update::State::NotInstalled,
            search: parts.search,
            search_hint: SEARCH_HINT,
            suggestions: suggest::Suggestions::default(),
            home_search: parts.home_search,
            home_highlight: 0,
            home_search_slot: parts.home_search_slot,
            home_opening: HomeOpening::Over,
            recent_menu_open: false,
            recent_menu_highlight: 0,
            recent_menu_focus: parts.recent_menu_focus,
            recent_anchor: AnchorBounds::default(),
            page_serial: 0,
            page_announced: None,
            page_filled: None,
            doc_page: parts.doc_page,
            page_slot,
            page_placed: std::cell::Cell::new(false),
            margins: Rc::default(),
            margins_placed: std::cell::Cell::new(false),
            panes_placed: std::cell::Cell::new([false; 2]),
            rendered: String::new(),
            diagrams: Vec::new(),
            diagram_store: diagrams::Diagrams::default(),
            diagram_sources: Vec::new(),
            diagram_scale: diagrams::scale_key(1.0),
            fence_nonce: String::new(),
            release_scheduled: false,
            display_scale: 1.0,
            diagram_viewer: None,
            diagram_open: false,
            diagram_focus: cx.focus_handle(),
            diagram_bounds: Default::default(),
            sharp_diagram: None,
            graph: None,
            camera: None,
            graph_bounds: Default::default(),
            paint_ms: Default::default(),
            frame_ms: Default::default(),
            last_frame: Default::default(),
            drag_last: None,
            drag_moved: false,
            figures: Vec::new(),
            palette: cl_mermaid::Palette::Dark,
            glass: glass::Levels::OPAQUE,
            zoom_seen: zoom::percent(cx),
            pane_width: 0.0,
            sidebar_open: parts.sidebar_open,
            details_open: parts.details_open,
            sidebar_shown: if parts.sidebar_open { 1.0 } else { 0.0 },
            details_shown: if parts.details_open { 1.0 } else { 0.0 },
            details_make_way: false,
            settings: parts.settings,
            _subscriptions: parts.subscriptions,
        }
    }
}
