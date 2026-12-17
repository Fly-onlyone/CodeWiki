---
tags: [core, codewiki-app, module]
---

# Controls Module

> The controls of a settings page as `doc_view` draws them: a row with its label, help and note, a select and a secret.

## What it does

This file draws the controls of a settings page: a setting's row, a select, and a secret field such as a token. A row has the setting's name and help text on the left and its control on the right, with a line under the control for a lock reason or the result of the last change.

## Source

- `crates/codewiki-app/src/doc_view/controls.rs` — module `codewiki_app::doc_view::controls`

## How it works

`setting_row` and `row` lay out one setting. The name is pushed down so it sits on the middle line of a 40 px control. With `fill`, the control side takes all the room left, for a long value such as a folder.

`under` decides the line below a control: first the reason it is locked, else the news of its last change ("Saving…", "Saved", or the error), each in its own tone. `caption` draws that line.

`select_control` draws a closed select. Without page controls it shows plain text. Otherwise it records where the control is on screen, so the list can hang under it, and a click asks the owner to open the list with a `SelectRequest`. With `typeahead`, typing on the closed select picks the matching option and runs its action. `choice_tint` colors an option's icon: a theme's icon takes a color of that theme, other icons take the hue of their kind.

`secret_control` has four states. Locked shows the reason. A saved secret shows what is known of it with Replace and Remove buttons. Otherwise a text field appears, with Cancel while typing over a saved one.

## Items

- `pub(super) fn under(locked: &Option<String>, note: &Option<Note>) -> Option<(String, Tone)>` — what stands under a control: why it cannot be changed, or else the news about its last change.
- `pub(super) fn caption(text: String, tone: Tone, cx: &App) -> Div` — one line of small text under a control, in a tone's color.
- `pub(super) enum Side` — how wide the control's side of a setting row is.
- `setting_row` — the row of one setting: its name, with a line of help under it, and its control beside them.
- `row` — `setting_row`, with the choice of how wide the control's side is. The name and help take the room the control leaves, and never less than `layout::LABEL_WIDTH`: in a pane too narrow for both, the control moves to a line of its own under them.
- `select_control` — the closed control of a select. A click asks the owner for its list; with `typeahead`, typing on it chooses (`Block::Select::typeahead`).
- `pub fn choice_tint(choice: &Choice, cx: &App) -> Option<Hsla>` — the color of a choice's icon. A theme's icon is in a color of that theme, as in the theme menu; any other takes the hue its kind has everywhere.
- `secret_control` — A setting that is typed once and hidden: its input, or what is known of the saved one with the means to replace or forget it.

## Depends on

- [[Doc View Module]] — uses `Page`, `SelectRequest`, `column`, `line`
- [[Settings Layout Module]] — uses `CONTROL_WIDTH`, `LABEL_WIDTH`, `ROW_GAP`, `ROW_SPACING`
- [[Doc Module]] — uses `Choice`, `SecretState`, `disabled`
- [[Icons Module]] — uses `color`, `tint`
- [[Themes Module]] — uses `entries`, `glyph_tint`
- [[Settings Module]] — uses `Note`
- [[Action]] — uses `Action`
- [[FieldId]] — uses `FieldId`

## Used by

- [[Doc View Module]] — from `choices_row`, `draw`, `draw_setting`, `draw_strip`
- [[Table Module]] — from `draw_row`, `holds_shares`, `row_keys`, `table_row`
- [[codewiki-app]] — from `settings_menu_view`

## Tested by

No test file reaches this code within three steps.

## Gotchas

- The secret's row keeps the control's height in every state, so the page does not jump when it changes.
- A select's list is not drawn here. The control only asks for it, and a missing `controls` handle falls back to read-only text.
- Widths come from the settings layout constants, so changing them changes every settings row.
- A switch row uses `Side::Fit`, and its lock reason or news goes under the help, not under the control, so a long caption cannot widen the control's side.
- A secret without a saved value and without a text input in `controls` draws nothing.

## See also

- [[_index]]
- [[codewiki-app]]
