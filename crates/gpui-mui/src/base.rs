//! What every pressable control shares: MUI's `ButtonBase`.
//!
//! A control built on [`Base`] knows whether the pointer is over it, whether
//! it is pressed and whether it has keyboard focus; it draws a ripple when
//! pressed; and Tab reaches it and Enter or Space press it.
//!
//! GPUI switches `.hover()` and `.active()` styles instantly. So that a
//! control can ease between its states, the state is kept here and the
//! control reads it while it renders.

use std::rc::Rc;
use std::time::Instant;

use gpui_kit::base::motion as kit;
use gpui_kit::{
    App, BoxShadow, ClickEvent, Div, ElementId, Entity, FocusHandle, Hsla, InteractiveElement as _,
    MouseButton, ParentElement as _, Pixels, Point, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, point,
};

use super::interaction;
use super::motion::{PRESS_IN, PRESS_OUT, scaled};
use super::ripple::{self, Wave};
use super::tokens::{curve, easing};
use crate::scale::px;

/// What a click does.
pub type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// What a press of the right or the middle button does, and where in the
/// window it was.
pub type OnSecondary = Rc<dyn Fn(MouseButton, Point<Pixels>, &mut Window, &mut App)>;

/// The remembered state of one control.
pub struct Touch {
    hovered: bool,
    pressed: bool,
    waves: Vec<Wave>,
    focus: FocusHandle,
}

impl Touch {
    fn press(&mut self, at: Option<ripple::Point>) {
        self.pressed = true;
        self.waves.push(Wave::new(at));
    }

    fn release(&mut self) {
        self.pressed = false;
        for wave in &mut self.waves {
            wave.release();
        }
    }
}

/// How a control's ripple is drawn.
#[derive(Clone, Copy)]
pub struct Ink {
    /// Corner radius of the control, in pixels.
    pub radius: f32,
    /// Start from the middle, as on an icon button.
    pub centered: bool,
    /// MUI's `currentColor`: the color of the control's text.
    pub color: Hsla,
}

/// The state of one control for this frame, and the means to wire it up.
pub struct Base {
    state: Entity<Touch>,
    pub hovered: bool,
    pub pressed: bool,
    /// How far the control is into its pressed look, from 0 to 1: quick to
    /// get there, slower to leave, so that a short click still shows.
    pub press: f32,
    /// Keyboard focus, while the keyboard was the last thing used. A press
    /// with the mouse does not give focus.
    pub focused: bool,
}

impl Base {
    /// The state of the control `id`. Call while rendering it.
    pub fn new(id: &ElementId, disabled: bool, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state(id.clone(), cx, |_, cx| Touch {
            hovered: false,
            pressed: false,
            waves: Vec::new(),
            // A tab stop is made on the handle. GPUI takes `tab_stop` and
            // `tab_index` from an element only for a handle it creates
            // itself; for one that is tracked, as here, it reads the
            // handle's own, which are off unless set. Without this no
            // control was a tab stop, and Tab went to the search box, the
            // one stop in the window, and stayed.
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
        });
        let now = Instant::now();
        let moving = state.update(cx, |touch, _| {
            if disabled {
                touch.hovered = false;
                touch.release();
            }
            touch.waves.retain(|wave| !wave.finished(now));
            // A ripple held at full size has nothing left to animate.
            touch.waves.iter().any(|wave| wave.moving(now))
        });
        if moving && !cx.reduce_motion() {
            window.request_animation_frame();
        }
        let (hovered, pressed) = {
            let touch = state.read(cx);
            (touch.hovered, touch.pressed)
        };
        let policy = if pressed {
            kit::Transition::new(scaled(PRESS_IN)).ease(easing(curve::EASE_OUT))
        } else {
            kit::Transition::new(scaled(PRESS_OUT)).ease(easing(curve::EASE_IN_OUT))
        };
        // Not `(id, "press")`: a button keeps its own glow under that name.
        let press = kit::transition(
            (id.clone(), "touch-press"),
            if pressed { 1.0 } else { 0.0 },
            policy,
            window,
            cx,
        );
        // The ring shows the keys' place: once the mouse is used, the control
        // the keys left keeps the focus but not the ring, as a browser's
        // `:focus-visible`.
        let focused = !disabled
            && state.read(cx).focus.is_focused(window)
            && window.last_input_was_keyboard();
        Self {
            hovered,
            pressed,
            press,
            focused,
            state,
        }
    }

    /// The control's focus handle, for a parent that moves the focus among
    /// several controls, as the arrow keys do in a row of tabs.
    pub fn handle(&self, cx: &App) -> FocusHandle {
        self.state.read(cx).focus.clone()
    }

    /// Whether Tab stops at the control. Every control does, until a parent
    /// that moves the focus with the arrow keys leaves one stop for the
    /// whole row (MUI's roving `tabIndex`,
    /// `useRovingTabIndex/useRovingTabIndex.js` in `@mui/utils`), or a
    /// control inside another is left out of the order (`tabIndex={-1}`).
    /// Call before [`attach`](Self::attach), which reads the handle.
    pub fn set_tab_stop(&self, tab_stop: bool, cx: &mut App) {
        self.state.update(cx, |touch, _| {
            if touch.focus.tab_stop != tab_stop {
                touch.focus = touch.focus.clone().tab_stop(tab_stop);
            }
        });
    }

    /// Make `element` the control: pointer and keyboard handling, and the
    /// ripple drawn over its content. A disabled control gets none of it.
    pub fn attach(
        &self,
        element: Stateful<Div>,
        ink: Ink,
        disabled: bool,
        on_click: Option<OnClick>,
        cx: &App,
    ) -> Stateful<Div> {
        if disabled {
            return element;
        }
        let focus = self.state.read(cx).focus.clone();
        let reduce = cx.reduce_motion();
        let opacity = interaction::current(cx).ripple;
        let (hover, down, up, up_out, click, paint) = (
            self.state.clone(),
            self.state.clone(),
            self.state.clone(),
            self.state.clone(),
            self.state.clone(),
            self.state.clone(),
        );
        element
            .track_focus(&focus)
            .cursor_pointer()
            .on_hover(move |hovered, _, cx| {
                hover.update(cx, |touch, cx| {
                    touch.hovered = *hovered;
                    if !*hovered {
                        touch.release();
                    }
                    cx.notify();
                });
            })
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                // A press with the mouse must not move keyboard focus.
                window.prevent_default();
                // A control inside another, such as the close button of a
                // tab, takes the press alone.
                cx.stop_propagation();
                let at = (event.position.x / px(1.), event.position.y / px(1.));
                down.update(cx, |touch, cx| {
                    touch.press(Some(at));
                    cx.notify();
                });
            })
            // Nor a press of the other buttons: GPUI gives focus on any, and
            // a right-click left the control with a ring that nothing took
            // away, drawn stronger than the selected row's fill.
            .on_mouse_down(MouseButton::Right, |_, window, _| window.prevent_default())
            .on_mouse_down(MouseButton::Middle, |_, window, _| window.prevent_default())
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                up.update(cx, |touch, cx| {
                    touch.release();
                    cx.notify();
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                up_out.update(cx, |touch, cx| {
                    if touch.pressed {
                        touch.release();
                        cx.notify();
                    }
                });
            })
            .on_click(move |event, window, cx| {
                if matches!(event, ClickEvent::Keyboard(_)) {
                    // A key press ripples from the middle and lets go at once.
                    click.update(cx, |touch, cx| {
                        touch.press(None);
                        touch.release();
                        cx.notify();
                    });
                }
                if let Some(on_click) = &on_click {
                    on_click(event, window, cx);
                }
            })
            .child(
                canvas(
                    |bounds, _, _| bounds,
                    move |_, bounds, window, cx| {
                        let touch = paint.read(cx);
                        if !reduce {
                            ripple::paint(
                                bounds,
                                ink.radius,
                                &touch.waves,
                                ink.centered,
                                (ink.color, opacity),
                                window,
                            );
                        } else if touch.pressed {
                            // Without motion a press is a plain tint.
                            ripple::paint_pressed(
                                bounds,
                                ink.radius,
                                (ink.color, opacity.1),
                                window,
                            );
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }
}

/// Call `on_secondary` when the right or the middle button is pressed on
/// `element`, which takes the press alone. With `None` the element is left
/// as it is.
pub fn secondary(element: Stateful<Div>, on_secondary: Option<OnSecondary>) -> Stateful<Div> {
    let Some(on_secondary) = on_secondary else {
        return element;
    };
    let middle = on_secondary.clone();
    element
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            on_secondary(MouseButton::Right, event.position, window, cx);
        })
        .on_mouse_down(MouseButton::Middle, move |event, window, cx| {
            window.prevent_default();
            cx.stop_propagation();
            middle(MouseButton::Middle, event.position, window, cx);
        })
}

/// The ring a control shows while it has keyboard focus. TradingAgent's
/// `focusRing`: `0 0 0 2px rgba(primary, 0.4)`.
pub fn focus_ring(primary: Hsla) -> BoxShadow {
    BoxShadow {
        color: primary.opacity(0.4),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: false,
    }
}

/// Whether the pointer is over an element that is not pressable, such as a
/// text field or a card.
pub struct Hover {
    state: Entity<bool>,
    pub hovered: bool,
}

impl Hover {
    /// The state of the element `id`. Call while rendering it.
    pub fn new(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let state = window.use_keyed_state(id.clone(), cx, |_, _| false);
        Self {
            hovered: *state.read(cx),
            state,
        }
    }

    /// Make `element` report the pointer.
    pub fn attach(&self, element: Stateful<Div>) -> Stateful<Div> {
        let state = self.state.clone();
        element.on_hover(move |hovered, _, cx| {
            state.update(cx, |state, cx| {
                *state = *hovered;
                cx.notify();
            });
        })
    }
}
