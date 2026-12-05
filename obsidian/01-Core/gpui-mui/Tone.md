---
tags: [core, gpui-mui]
---

# Tone

> What kind of news something is.

## What it does

`Tone` is the one word the app uses for what kind of news a piece of UI carries: neutral, tertiary, success, info, warning or error. It is MUI's `severity` for an alert and the `color` of a chip (Material UI 9.6.0). Alerts, chips, toasts, text field helper lines, document cells and illustrations all take a `Tone` and so share the same colors. It is defined in the `gpui-mui` crate, in `crates/gpui-mui/src/feedback.rs`, which also draws the chip. The chip's label has MUI's line height of 1.5 (`CHIP_LINE`).

## Source

- `crates/gpui-mui/src/feedback.rs` — definition of `Tone`

## How it works

`Tone::color` looks up the theme at call time: neutral is the muted text color, tertiary is the sidebar primary color, and success, info, warning and error are the theme's own. A theme change therefore changes every tone with no extra work. The tone does not use the `Host` global.

`Tone::icon` picks the alert icon: a success, warning or error icon, and the info icon for the other three.

## Items

Declared as `pub enum Tone`.

Members:

- `pub fn color(self, cx: &App) -> Hsla` — the color that stands for this tone.
- `pub fn icon(self) -> Glyph` — the icon an alert of this tone starts with.

## Depends on

- [[Glyph]] — uses `Glyph`

## Used by

- [[Doc Module]] — from `Cell`, `Stat`, `chip`, `tone`
- [[Doc View Module]] — from `caption`, `row`, `setting_row`, `under`
- [[Feedback Module]] — from `alert`, `alert_titled`, `chip`
- [[Text Field Module]] — from `TextField`, `helper`
- [[Illustration Module]] — from `tone_of`
- [[Settings Pages Module]] — from `job`
- [[Toasts Module]] — from `Notice`
- [[Snackbar Module]] — from `Content`

## Gotchas

- `Neutral` is the default. A piece that is given no tone looks muted.
- `Tertiary` is for labels that are no news, such as the kind of a thing. Do not use it for a status. Its color is the theme's sidebar primary, not the host's tertiary accent that colors a selected row's bar.
- `Neutral`, `Tertiary` and `Info` share one icon, so the icon alone cannot tell them apart; the color does.
- The color needs the app context, so it is read at draw time and must not be cached across a theme change.

## See also

- [[_index]]
- [[Feedback Module]]
