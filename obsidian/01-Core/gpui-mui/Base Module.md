---
tags: [core, gpui-mui, module]
---

# Base Module

> What every pressable control shares: MUI's `ButtonBase`.

## What it does

The shared core of every pressable control, like MUI's `ButtonBase`, in the [[gpui-mui]] crate. A control calls `Base::new` while it renders and gets its state for this frame: `hovered`, `pressed`, `focused`, and `press`, a 0 to 1 value for how far it is into its pressed look. `Base::attach` then wires pointer, keyboard focus and click handling onto the element and paints the ripple over it.

GPUI switches hover and active styles instantly. Keeping the state here lets a control ease between looks instead. `Hover` is a small sibling for things that are not pressable, such as a text field or a table row.

## Source

- `crates/gpui-mui/src/base.rs` — module `gpui_mui::base`

## How it works

State lives in a `Touch` entity keyed on the control's id: hover, pressed, the running ripple waves and a focus handle. `Base::new` drops finished waves, and asks for another animation frame while a wave still moves (unless the user reduces motion).

`press` is a transition toward 1 while pressed and toward 0 otherwise. Going in it is fast (`PRESS_IN`), going out slow (`PRESS_OUT`), so a short click still shows its pressed look before it fades. Controls read `press` to fill, darken or sink; see [[Interaction Module]] for the strengths.

`focused` is true only for a control that holds focus while the last input was the keyboard, like a browser's focus-visible. Once the mouse is used, the control keeps focus but not the ring.

Two helpers serve a parent that manages focus. `handle` returns the control's focus handle, so a row of tabs can move focus with the arrow keys. `set_tab_stop` says whether Tab stops at the control. Every control is a tab stop by default. A parent can leave one stop for a whole row (MUI's roving tab index), or take a control out of the order, as a tab's close button is. Call it before `attach`, which reads the handle.

`attach` adds the handlers. Hover sets the flag and releases on leave. Left mouse down stops propagation, prevents default (so a mouse press does not take keyboard focus), and starts a wave at the pointer. Right and middle mouse down only prevent default. Mouse up or up-outside releases it. A keyboard click starts and releases a centred wave at once. A canvas child paints the waves (see [[Ripple Module]]). With reduced motion it paints a plain tint while pressed.

`secondary` adds right and middle button handlers that call an `OnSecondary` with the button and the pointer position.

## Items

- `pub type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>` — what a click does.
- `pub type OnSecondary = Rc<dyn Fn(MouseButton, Point<Pixels>, &mut Window, &mut App)>` — what a press of the right or the middle button does, and where in the window it was.
- `pub struct Touch` — the remembered state of one control.
- `pub struct Ink` — how a control's ripple is drawn.
- `pub struct Base` — the state of one control for this frame, and the means to wire it up.
- `pub fn secondary(element: Stateful<Div>, on_secondary: Option<OnSecondary>) -> Stateful<Div>` — call `on_secondary` when the right or the middle button is pressed on `element`, which takes the press alone. With `None` the element is left as it is.
- `pub fn focus_ring(primary: Hsla) -> BoxShadow` — the ring a control shows while it has keyboard focus. TradingAgent's `focusRing`: `0 0 0 2px rgba(primary, 0.4)`.
- `pub struct Hover` — whether the pointer is over an element that is not pressable, such as a text field or a card.

## Depends on

- [[Wave]] — uses `Wave`, `finished`, `moving`, `new`
- [[Ripple Module]] — uses `Point`, `paint`, `paint_pressed`
- [[Motion Module (mui)]] — uses `PRESS_IN`, `PRESS_OUT`
- [[Curve Module]] — uses `EASE_IN_OUT`, `EASE_OUT`
- [[Interaction Module]] — uses `current`
- [[Motion Scale Module]] — uses `scaled`
- [[Scale Module]] — uses `px`
- [[Tokens Module]] — uses `easing`

## Used by

- [[Checkbox Module]] — from `Checkbox`, `render`
- [[Button]] — from `Button`, `render`
- [[IconButton]] — from `IconButton`, `render`
- [[ListItemButton]] — from `ListItemButton`, `render`
- [[Select]] — from `Select`, `render`
- [[codewiki-app]] — from `toasts_view`
- [[Doc View Module]] — from `table_row`
- [[Button Module]] — from `render`

## Gotchas

- The press transition uses the name `touch-press`, not `press`, because `Button` keeps its own glow state under `press` for the same id.
- The focus handle is made with `tab_index(0)` and `tab_stop(true)`. GPUI reads those from a tracked handle, not from the element. Without them no control was a tab stop and Tab stayed in the search box.
- `set_tab_stop` rebuilds the handle only when the value changes. Call it each frame before `attach`; a later call does not reach this frame's handlers.
- A disabled control gets no handlers and no ripple, and its hover and press state is cleared.
- Left mouse down stops propagation so a control inside another, such as a tab's close button, takes the press alone. `secondary` does the same for the right and middle buttons.
- A right or middle press must not take focus. GPUI gives focus on any button, and a right click once left a ring that nothing took away.
- `focused` is only keyboard focus. A mouse press does not give it.
- Sizes go through the crate's `px`, so the zoom the host sets reaches every control here.

## See also

- [[_index]]
- [[gpui-mui]]
