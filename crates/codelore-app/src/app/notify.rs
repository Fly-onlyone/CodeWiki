use crate::*;

impl AppView {
    /// Carry out what reaches the app from outside GPUI, one event at a
    /// time, for as long as the window lives.
    pub(crate) fn listen(
        &mut self,
        events: async_channel::Receiver<Event>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hwnd = win32::hwnd(window);
        // Started for the tray, the window has never been on screen. GPUI
        // puts it in its place when it is first activated; showing it before
        // that would show it where Windows happens to put a new window.
        let mut placed = !startup::launch().tray;
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(event) = events.recv().await {
                // Hiding and showing make Windows call into GPUI before they
                // return, so both are done here, between two updates of the
                // app, where GPUI is in the middle of nothing.
                if matches!(event, Event::Hide)
                    && let Some(hwnd) = hwnd
                {
                    win32::hide(hwnd);
                }
                let Ok(show) = this.update_in(cx, |this, _, cx| this.handle_event(event, cx))
                else {
                    return;
                };
                if !show {
                    continue;
                }
                if let Some(hwnd) = hwnd
                    && placed
                {
                    if let Ok(Some(home)) = this.update_in(cx, |_, _, cx| first_place(cx)) {
                        win32::keep_on_screen(hwnd, home);
                    }
                    if !win32::is_visible(hwnd) {
                        win32::show(hwnd);
                    }
                }
                placed = true;
                // Restores a minimized window and brings it to the front. The
                // retry of the embedding server, stopped while the window was
                // hidden, goes on, whatever showed the window.
                if this
                    .update_in(cx, |this, window, cx| {
                        window.activate_window();
                        this.resume_embed_retry(cx);
                    })
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// Bring the window to the main screen when it was activated beside every
    /// one: the taskbar and Alt+Tab restore it without an [`Event`]. In a task
    /// of its own, between two updates, as in [`Self::listen`].
    pub(crate) fn keep_window_on_screen(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hwnd) = self.hwnd.filter(|hwnd| !win32::is_on_a_screen(*hwnd)) else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Some(home)) = this.update_in(cx, |_, _, cx| first_place(cx)) {
                win32::keep_on_screen(hwnd, home);
            }
        })
        .detach();
    }

    /// Carry out one event. Returns whether the window is to be shown and
    /// brought to the front afterwards.
    pub(crate) fn handle_event(&mut self, event: Event, cx: &mut Context<Self>) -> bool {
        if event.is_use() {
            // What was asked for runs at full speed.
            efficiency::tray(cx);
        }
        match event {
            Event::Handover(request) => {
                log::info!(
                    "a second launch handed over: folder {:?}, view {:?}",
                    request.repo,
                    request.view
                );
                // Started for the tray, it wants no window; the app runs.
                let show = !request.tray;
                self.open_request(request, cx);
                show
            }
            Event::Hide => {
                self.after_hide(cx);
                false
            }
            Event::TrayTouched => false,
            Event::Show => true,
            Event::Menu(command) => self.run_tray_command(command, cx),
            Event::Quit => {
                log::info!("asked to stop from the console");
                self.quit(cx)
            }
            Event::Notification { tag, action_id } => {
                log::info!("a Windows notification was clicked: {tag}");
                if let Some(action) = self.toasts.route(&tag, action_id.as_deref()) {
                    self.run_action(&action, cx);
                }
                true
            }
        }
    }

    /// Whether the window is on screen: not hidden in the tray, not
    /// minimized, and not beside every screen.
    pub(crate) fn window_on_screen(&self) -> bool {
        self.hwnd.is_none_or(|hwnd| {
            win32::is_visible(hwnd) && !win32::is_minimized(hwnd) && win32::is_on_a_screen(hwnd)
        })
    }

    /// Whether the window is the one the user works in. A window on screen
    /// may lie behind others, where nobody sees what it shows.
    pub(crate) fn window_in_front(&self) -> bool {
        self.hwnd.is_none_or(win32::is_foreground)
    }

    /// Tell the user something: a toast in the window's corner while the
    /// window is on screen, a Windows notification while it is hidden or
    /// minimized, and both for news that comes unasked while the window is
    /// on screen behind another (`toasts::place`).
    pub(crate) fn notify_user(&mut self, notice: toasts::Notice, cx: &mut Context<Self>) {
        let place = toasts::place(
            notice.throttle,
            self.window_on_screen(),
            self.window_in_front(),
        );
        if place != toasts::Place::System {
            let key = notice.key.clone();
            // Before the offer to Windows: a toast takes the place of a
            // notice that waits there with its key (`Toasts::push`).
            let seq = self.toasts.push(notice.clone());
            log::info!("toast {key}");
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(mui::motion::scaled(mui::motion::TOAST_HOLD))
                    .await;
                this.update(cx, |this, cx| {
                    if this.toasts.expire(seq) {
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
            cx.notify();
        }
        if place != toasts::Place::Toast {
            match self.toasts.offer(notice, std::time::Instant::now()) {
                toasts::Offer::Now(notice) => {
                    log::info!("Windows notification {}", notice.key);
                    if place == toasts::Place::Both {
                        // The window is on screen: GPUI's call would have
                        // Windows ask it to draw in the middle of this
                        // update.
                        self.send_own_notification(&notice);
                    } else {
                        self.show_system_notification(&notice, cx);
                    }
                }
                toasts::Offer::Later(Some(wait)) => self.tell_when_due(wait, cx),
                toasts::Offer::Later(None) => {}
            }
        }
    }

    /// After `wait`, tell the notices whose wait for Windows is over, as a
    /// toast when the window is on screen by then; and wait again for any
    /// that are not due yet.
    pub(crate) fn tell_when_due(&mut self, wait: std::time::Duration, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |this, cx| {
                let now = std::time::Instant::now();
                for notice in this.toasts.take_due(now) {
                    this.notify_user(notice, cx);
                }
                if let Some(wait) = this.toasts.next_due(now) {
                    this.tell_when_due(wait, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The toasts in the window's corner, drawn over everything, with the
    /// ones just taken off fading out. `None` when there are none.
    pub(crate) fn toasts_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let mut cards = Vec::new();
        let leaving = self.toasts.leaving().iter().map(|toast| (toast, false));
        let shown = self.toasts.shown().iter().map(|toast| (toast, true));
        for (toast, present) in leaving.chain(shown) {
            let id = ElementId::from(("toast", toast.seq as usize));
            let sample = Presence::new(id.clone(), present)
                .transition(Transition::new(mui::motion::scaled(mui::motion::EXIT)))
                .sample(window, cx);
            if !sample.should_render() {
                continue;
            }
            let key = toast.notice.key.clone();
            let notice = &toast.notice;
            let action = notice.action.as_ref().map(|(label, action)| {
                let (action, key) = (action.clone(), key.clone());
                let run: mui::base::OnClick =
                    Rc::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.run_action(&action, cx);
                        this.dismiss_toast(&key, cx);
                    }));
                (SharedString::from(label.clone()), run)
            });
            let close: mui::base::OnClick = Rc::new(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.dismiss_toast(&key, cx)),
            );
            let content = mui::snackbar::Content {
                tone: notice.tone,
                icon: notice.topic.icon(),
                title: notice.title.clone().into(),
                body: notice.body.clone().map(SharedString::from),
                action,
                on_close: close,
            };
            cards.push(
                div()
                    .opacity(sample.progress)
                    .child(
                        mui::snackbar::snackbar(id.clone(), content, cx).enter(id, Enter::toast()),
                    )
                    .into_any_element(),
            );
        }
        // Drawn after the page, as the palette is: the shell paints the
        // generated page over the app's own view.
        (!cards.is_empty()).then(|| deferred(mui::snackbar::stack(cards)).into_any_element())
    }

    /// Take a toast off, and draw the window again.
    pub(crate) fn dismiss_toast(&mut self, key: &str, cx: &mut Context<Self>) {
        if self.toasts.dismiss(key) {
            cx.notify();
        }
    }

    /// Write the name and the logo above the app's notifications to the
    /// registry, once. Without them a notification still shows, so a failure
    /// is only logged.
    pub(crate) fn register_identity(&mut self) {
        if self.identity_registered {
            return;
        }
        self.identity_registered = true;
        match identity::register(APP_IDENTITY, cl_core::APP_NAME, icons::LOGO_BYTES) {
            Ok(written) if !written.is_empty() => log::info!(
                "registered {APP_IDENTITY} for Windows notifications: wrote {}",
                written.join(", ")
            ),
            Ok(_) => {}
            Err(error) => log::warn!("could not register the notification icon: {error}"),
        }
    }

    /// Show a notice as a Windows notification, GPUI's way. Only while the
    /// window is hidden or minimized: the call waits for Windows, which
    /// meanwhile asks a window on screen to draw, in the middle of the
    /// update this runs in. For a window on screen there is
    /// [`Self::send_own_notification`].
    pub(crate) fn show_system_notification(
        &mut self,
        notice: &toasts::Notice,
        cx: &mut Context<Self>,
    ) {
        // Windows shows a notification only of an app it knows by name. The
        // name is set once per process, just before its first Windows
        // notification, not at start: it also decides which taskbar button
        // the window belongs to, so a run that never notifies keeps the
        // button Windows gave it at start.
        if !self.identity_set {
            self.register_identity();
            cx.set_app_identity(APP_IDENTITY, cl_core::APP_NAME);
            self.identity_set = true;
        }
        cx.show_system_notification(toasts::system(notice));
    }

    /// Show a notice as a Windows notification while the window is on
    /// screen, from the app's own thread for it (`notifier.rs`). A click on
    /// it arrives as [`Event::Notification`], like a click on one GPUI sent.
    /// The app's name is not given to the process here: a notifier made by
    /// id does not need it, and the taskbar button stays as it is.
    pub(crate) fn send_own_notification(&mut self, notice: &toasts::Notice) {
        self.register_identity();
        if self.own_notifier.is_none() {
            let to_app = self.to_app.clone();
            self.own_notifier = notifier::Sender::start(APP_IDENTITY, move |tag, action_id| {
                _ = to_app.try_send(Event::Notification { tag, action_id });
            });
        }
        let sent = self
            .own_notifier
            .as_ref()
            .is_some_and(|notifier| notifier.show(notice));
        if !sent {
            // The toast in the window says it all the same.
            log::warn!(
                "no thread to send the Windows notification {} from",
                notice.key
            );
        }
    }

    /// The window has just been hidden. The first time ever, say that the
    /// app is still there: a window that closes and a program that goes on
    /// is not what closing means elsewhere.
    pub(crate) fn after_hide(&mut self, cx: &mut Context<Self>) {
        log::info!("the window is hidden; the app stays in the tray");
        self.stop_embed_retry();
        if prefs::read(TRAY_HINT).is_some() {
            return;
        }
        prefs::write(TRAY_HINT, "shown");
        // The window was just hidden, so this one always goes to Windows.
        self.show_system_notification(
            &toasts::Notice {
                key: TRAY_HINT.into(),
                tone: Tone::Info,
                topic: toasts::Topic::App,
                title: format!("{} is still running", cl_core::APP_NAME),
                body: Some(
                    "Click its icon in the notification area to open it again, right-click the icon to quit."
                        .into(),
                ),
                action: None,
                throttle: false,
            },
            cx,
        );
    }

    /// Carry out a row of the tray menu. Returns whether the window is to be
    /// shown.
    pub(crate) fn run_tray_command(
        &mut self,
        command: tray::Command,
        cx: &mut Context<Self>,
    ) -> bool {
        log::info!("tray menu: {command:?}");
        match command {
            tray::Command::Open => true,
            // Without the window: the tray says when it is done.
            tray::Command::Sync => {
                self.sync(cx);
                false
            }
            tray::Command::Recent(path) => {
                self.open_repo_folder(path, Landing::FirstPage, cx);
                true
            }
            tray::Command::Settings => {
                self.open_settings(None, cx);
                true
            }
            tray::Command::CheckUpdates => {
                // The result shows on the settings' Updates page.
                self.open_settings(Some(settings::Category::Updates), cx);
                self.check_for_update(cx);
                true
            }
            // Home offers the newer release.
            tray::Command::ShowUpdate => {
                self.open_home(cx);
                true
            }
            tray::Command::Quit => self.quit(cx),
        }
    }

    /// End the app, and with it its backend (`on_app_quit` in `main`). Not
    /// with unsaved edits, which would be lost without a word: the app then
    /// stays, says so, and returns true, for its window to be shown.
    pub(crate) fn quit(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_leave() {
            cx.notify();
            return true;
        }
        log::info!("quitting, as asked");
        // Takes the icon away at once; Windows would otherwise keep it until
        // the pointer passes over it.
        self.tray = None;
        cx.quit();
        false
    }

    /// Open what a second launch asked for: its folder, on its view, or the
    /// view alone in the repository that is open. A launch that named
    /// neither only brought the window up.
    pub(crate) fn open_request(&mut self, request: instance::Request, cx: &mut Context<Self>) {
        if self.backend.is_none() {
            // Still connecting. `connect` comes back to it.
            self.pending_request = Some(request);
            return;
        }
        match request.repo {
            Some(path) => {
                self.asked = Some(ready::label(request.view.as_deref().unwrap_or_default()));
                self.requested_view = request.view;
                self.open_repo_folder(path, Landing::Startup, cx);
            }
            None if request.view.is_some() && self.repo.is_some() => {
                self.asked = Some(ready::label(request.view.as_deref().unwrap_or_default()));
                self.requested_view = request.view;
                self.open_startup_view(cx);
                cx.notify();
            }
            None => {}
        }
    }
}
