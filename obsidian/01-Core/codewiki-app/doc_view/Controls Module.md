---
tags: [core, codewiki-app, module]
---

# Controls Module

> The controls of a settings page as `doc_view` draws them: a row with its label, help and note, a select and a secret.

## Source

- `crates/codewiki-app/src/doc_view/controls.rs` — module `codewiki_app::doc_view::controls`

## How it works

1. `draw` in [[Doc View Module]] calls `under`.
2. `choices_row` and `draw` in [[Doc View Module]] call `setting_row`. `setting_row` calls `row`.
3. `draw_setting` in [[Doc View Module]] calls `row`. `row` calls `caption`.
4. `draw` in [[Doc View Module]] calls `select_control`. `select_control` calls `choice_tint`.
5. `AppView::settings_menu_view` in [[codewiki-app]] calls `choice_tint`. `choice_tint` calls `entries`, then `glyph_tint` (both in [[Themes Module]]), then `tint` in [[Icons Module]].

1 more entry point: `secret_control`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn under(locked: &Option<String>, note: &Option<Note>) -> Option<(String, Tone)>` — what stands under a control: why it cannot be changed, or else the news about its last change.
- `pub(super) fn caption(text: String, tone: Tone, cx: &App) -> Div` — one line of small text under a control, in a tone's color.
- `setting_row` — the row of one setting: its name, with a line of help under it, and its control beside them.
- `row` — `setting_row`, with the choice of how wide the control's side is: `fill` gives it all the room that is left, for a value that is shown and may be long, such as a folder.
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

## See also

- [[_index]]
- [[codewiki-app]]
