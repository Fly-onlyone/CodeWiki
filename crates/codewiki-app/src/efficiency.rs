//! Windows' efficiency mode for the app's own process while nobody uses it.
//!
//! The app runs all day: minimized, behind the editor, or hidden in the
//! tray. While it is idle the process asks Windows for what Task Manager's
//! "Efficiency mode" sets (`win32::set_efficiency_mode`), and its animations
//! stand still (`motion::refresh`). It wakes at once when the user comes
//! back to it.
//!
//! Only this process: the backend, which scans and syncs for coding agents
//! too, keeps its speed, and is started at normal priority whatever this
//! process has (`cw_client`).
//!
//! The rules are in [`Idler`], which knows nothing of GPUI or Windows; the
//! functions below feed it what the window and the tray say, and carry out
//! what it decides.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use gpui_kit::{App, Global, Task};

/// How long a window on screen that lost the focus, or that the pointer last
/// moved over, stays at full speed.
pub const UNFOCUSED_GRACE: Duration = Duration::from_secs(30);
/// How long a click on the tray icon wakes the app for: its menu opens at
/// full speed, and a row chosen in it runs at full speed.
pub const TRAY_GRACE: Duration = Duration::from_secs(10);

/// When the app is idle. Awake while its window is on screen and has the
/// focus, and for a while after something showed that the user is there:
/// the window lost the focus or came back on screen ([`UNFOCUSED_GRACE`]),
/// the pointer moved over it, the tray icon was clicked ([`TRAY_GRACE`]).
/// A window that is minimized or hidden in the tray is idle at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Idler {
    /// The window has the focus.
    active: bool,
    /// The window is on screen: neither minimized nor hidden.
    visible: bool,
    /// Awake until then, whatever the window does; `None` when nothing
    /// keeps the app awake but the window's focus.
    awake_until: Option<Instant>,
}

impl Idler {
    /// The app as it starts: awake for a while, until its window says
    /// whether it has the focus.
    pub fn new(visible: bool, active: bool, now: Instant) -> Self {
        Self {
            active,
            visible,
            awake_until: visible.then(|| now + UNFOCUSED_GRACE),
        }
    }

    /// The window gained or lost the focus.
    pub fn activation(&mut self, active: bool, now: Instant) {
        self.active = active;
        if !active && self.visible {
            self.awake_until = Some(now + UNFOCUSED_GRACE);
        }
    }

    /// The window came on screen, or was minimized or hidden.
    pub fn visibility(&mut self, visible: bool, now: Instant) {
        self.visible = visible;
        self.awake_until = visible.then(|| now + UNFOCUSED_GRACE);
    }

    /// The pointer moved, scrolled or clicked over the window.
    pub fn input(&mut self, now: Instant) {
        if self.visible {
            self.awake_until = Some(now + UNFOCUSED_GRACE);
        }
    }

    /// The tray icon was clicked, or a row of its menu chosen.
    pub fn tray(&mut self, now: Instant) {
        let until = now + TRAY_GRACE;
        self.awake_until = Some(self.awake_until.map_or(until, |was| was.max(until)));
    }

    /// Whether the app is idle at `now`.
    pub fn idle(&self, now: Instant) -> bool {
        let in_use = self.active && self.visible;
        let kept = self.awake_until.is_some_and(|until| now < until);
        !in_use && !kept
    }

    /// When the app turns idle unless something happens first; `None` when
    /// only an event can change it.
    pub fn next_change(&self, now: Instant) -> Option<Instant> {
        if self.active && self.visible {
            return None;
        }
        self.awake_until.filter(|until| *until > now)
    }

    /// Whether the window has the focus and is on screen: the pointer over
    /// it changes nothing then.
    fn in_use(&self) -> bool {
        self.active && self.visible
    }
}

/// The app's [`Idler`], what was last carried out, and the timer that looks
/// again when the app may turn idle. Its observers hear when the app turns
/// idle or wakes, and only then.
struct Efficiency {
    idler: Cell<Idler>,
    /// The process is in efficiency mode.
    idle: bool,
    /// When the timer fires; `None` while there is none.
    check_at: Cell<Option<Instant>>,
    check: RefCell<Option<Task<()>>>,
}

impl Global for Efficiency {}

/// Start watching, with the window as it is now. Call once, when the window
/// is made.
pub fn init(visible: bool, active: bool, cx: &mut App) {
    let idler = Idler::new(visible, active, Instant::now());
    let idle = idler.idle(Instant::now());
    // Set either way: a process started by one in efficiency mode (the app
    // that relaunches itself after an update, say) may start with its idle
    // priority.
    crate::win32::set_efficiency_mode(idle);
    cx.set_global(Efficiency {
        idler: Cell::new(idler),
        idle,
        check_at: Cell::new(None),
        check: RefCell::new(None),
    });
    crate::motion::refresh(cx);
    settle(cx);
}

/// Whether the app is idle now: its process in efficiency mode, its
/// animations still. Work that only the window shows can wait until it
/// wakes, which [`observe`] tells.
pub fn is_idle(cx: &App) -> bool {
    cx.try_global::<Efficiency>()
        .is_some_and(|state| state.idle)
}

/// The window gained or lost the focus.
pub fn activation(active: bool, cx: &mut App) {
    feed(cx, |idler, now| idler.activation(active, now));
}

/// The window came on screen, or was minimized or hidden.
pub fn visibility(visible: bool, cx: &mut App) {
    feed(cx, |idler, now| idler.visibility(visible, now));
}

/// The pointer moved, scrolled or clicked over the window. Cheap while the
/// window has the focus, as it is called for every move.
pub fn input(cx: &mut App) {
    let Some(state) = cx.try_global::<Efficiency>() else {
        return;
    };
    if state.idler.get().in_use() {
        return;
    }
    feed(cx, |idler, now| idler.input(now));
}

/// The tray icon was clicked, or a row of its menu chosen.
pub fn tray(cx: &mut App) {
    feed(cx, |idler, now| idler.tray(now));
}

/// Change the idler with `change`, and carry out what it then says.
fn feed(cx: &mut App, change: impl FnOnce(&mut Idler, Instant)) {
    let Some(state) = cx.try_global::<Efficiency>() else {
        return;
    };
    let mut idler = state.idler.get();
    change(&mut idler, Instant::now());
    state.idler.set(idler);
    settle(cx);
}

/// Carry out what the idler says now: enter or leave efficiency mode when it
/// changed, and look again when it may change by itself.
fn settle(cx: &mut App) {
    let Some(state) = cx.try_global::<Efficiency>() else {
        return;
    };
    let now = Instant::now();
    let idler = state.idler.get();
    let idle = idler.idle(now);
    let next = idler.next_change(now);
    // A timer that fires before `next` looks again then and sets the next
    // one: the pointer moves the time on at every move, and a timer for each
    // would be many.
    let timer_due = match (next, state.check_at.get()) {
        (Some(next), Some(set)) => next < set,
        (Some(_), None) => true,
        (None, _) => false,
    };
    if next.is_none() {
        state.check_at.set(None);
        state.check.borrow_mut().take();
    }
    if timer_due && let Some(next) = next {
        state.check_at.set(Some(next));
        let task = cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(next.saturating_duration_since(Instant::now()))
                .await;
            cx.update(|cx| {
                if let Some(state) = cx.try_global::<Efficiency>() {
                    state.check_at.set(None);
                }
                settle(cx);
            });
        });
        // Replacing a task cancels the one it replaces.
        state.check.replace(Some(task));
    }
    if idle == state.idle {
        return;
    }
    log::info!(
        "{}",
        if idle {
            "the app is idle: efficiency mode on"
        } else {
            "the app is in use: efficiency mode off"
        }
    );
    crate::win32::set_efficiency_mode(idle);
    // Through `global_mut`, so that observers hear of it.
    cx.global_mut::<Efficiency>().idle = idle;
    crate::motion::refresh(cx);
}

/// Call `on_change` when the app turns idle or wakes.
pub fn observe<V: 'static>(
    cx: &mut gpui_kit::Context<V>,
    mut on_change: impl FnMut(&mut V, &mut gpui_kit::Context<V>) + 'static,
) -> gpui_kit::Subscription {
    cx.observe_global::<Efficiency>(move |view, cx| on_change(view, cx))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    /// A window on screen with the focus.
    fn in_use(now: Instant) -> Idler {
        let mut idler = Idler::new(true, true, now);
        idler.activation(true, now);
        idler
    }

    #[test]
    fn a_window_in_use_is_never_idle() {
        let start = Instant::now();
        let idler = in_use(start);
        assert!(!idler.idle(start + UNFOCUSED_GRACE * 10));
        assert_eq!(idler.next_change(start), None);
    }

    #[test]
    fn a_window_that_lost_the_focus_turns_idle_after_the_grace() {
        let start = Instant::now();
        let mut idler = in_use(start);
        idler.activation(false, start);
        assert!(!idler.idle(start + UNFOCUSED_GRACE - SECOND));
        assert!(idler.idle(start + UNFOCUSED_GRACE));
        assert_eq!(idler.next_change(start), Some(start + UNFOCUSED_GRACE));
    }

    #[test]
    fn the_focus_back_wakes_the_app_at_once() {
        let start = Instant::now();
        let mut idler = in_use(start);
        idler.activation(false, start);
        let later = start + UNFOCUSED_GRACE * 2;
        assert!(idler.idle(later));
        idler.activation(true, later);
        assert!(!idler.idle(later));
    }

    #[test]
    fn a_minimized_or_hidden_window_is_idle_at_once() {
        let start = Instant::now();
        let mut idler = in_use(start);
        // Windows may leave a minimized window with the focus.
        idler.visibility(false, start);
        assert!(idler.idle(start));
        assert_eq!(idler.next_change(start), None);
        idler.activation(false, start);
        assert!(idler.idle(start));
    }

    #[test]
    fn a_window_back_on_screen_wakes_the_app_even_without_the_focus() {
        let start = Instant::now();
        let mut idler = in_use(start);
        idler.activation(false, start);
        idler.visibility(false, start);
        let later = start + SECOND;
        idler.visibility(true, later);
        assert!(!idler.idle(later));
        assert!(idler.idle(later + UNFOCUSED_GRACE));
    }

    #[test]
    fn the_pointer_over_an_unfocused_window_wakes_it_and_restarts_the_grace() {
        let start = Instant::now();
        let mut idler = in_use(start);
        idler.activation(false, start);
        let later = start + UNFOCUSED_GRACE * 2;
        assert!(idler.idle(later));
        idler.input(later);
        assert!(!idler.idle(later));
        assert!(!idler.idle(later + UNFOCUSED_GRACE - SECOND));
        assert!(idler.idle(later + UNFOCUSED_GRACE));
    }

    #[test]
    fn the_pointer_does_not_wake_a_hidden_window() {
        let start = Instant::now();
        let mut idler = in_use(start);
        idler.visibility(false, start);
        idler.input(start);
        assert!(idler.idle(start));
    }

    #[test]
    fn a_tray_click_wakes_a_hidden_app_for_a_while() {
        let start = Instant::now();
        let mut idler = in_use(start);
        idler.activation(false, start);
        idler.visibility(false, start);
        idler.tray(start);
        assert!(!idler.idle(start + TRAY_GRACE - SECOND));
        assert!(idler.idle(start + TRAY_GRACE));
    }

    #[test]
    fn a_tray_click_does_not_shorten_a_longer_grace() {
        let start = Instant::now();
        let mut idler = in_use(start);
        idler.activation(false, start);
        idler.tray(start);
        assert!(!idler.idle(start + UNFOCUSED_GRACE - SECOND));
    }

    #[test]
    fn an_app_started_for_the_tray_is_idle_at_once() {
        let start = Instant::now();
        let idler = Idler::new(false, false, start);
        assert!(idler.idle(start));
    }

    #[test]
    fn an_app_started_on_screen_is_awake_until_its_window_says_more() {
        let start = Instant::now();
        let idler = Idler::new(true, false, start);
        assert!(!idler.idle(start));
        assert!(idler.idle(start + UNFOCUSED_GRACE));
    }
}
