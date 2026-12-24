---
tags: [core, codelore-app]
---

# Action

> What following a link or pressing a row does.

## What it does

`Action` names what should happen when the user follows a link, presses a row or clicks a button on a generated page. It is plain data: a page function builds a [[Doc]] that holds actions, and the drawing code hands the chosen one back to the app, which runs it.

This split keeps pages free of window code. A page says "open this note" or "turn autostart on" and does not know how. A test can read the actions of a page without a window.

## Source

- `crates/codelore-app/src/doc.rs` — definition of `Action`

## How it works

The variants fall into a few groups.

- Navigation: `Note`, `Symbol` and `File` open a note, a symbol page or a source file page. `Settings` opens the settings at a [[Category]], or at the first one. `OpenRepo`, `OpenReview` and `OpenFolder` move between repositories.
- Switches and choices of the app: `Motion`, `Zoom`, `Theme`, `Autostart`, `AutoUpdate`, `AutoExplain`, `AutoExplainCount`, `AgentsOpen`, `AgentsClose`, `AgentsFacts`, `OpenLast`, `RememberFolders`, `Backdrop`, `TabsOn`, `NotesInNewTab`, `ErrorReports` and `LogLevel`. The `bool` variants carry the new state the click asks for, not a toggle. `AutoExplainCount` carries a [[Count]]: how many waiting notes a session explains by itself. `AgentsOpen` and `AgentsClose` are the switches for what coding agents may do with the project list: add projects, remove projects. `AgentsFacts` lets agents get a file's wiki facts before an edit.
- Proposal review: `ProposalReview` carries a mode that says who decides the wiki's proposals. Ask and Auto are saved at once. Approve everything only arms the choice, and `ProposalReviewConfirmed`, sent by the second click after the warning, saves it.
- Agent folders: `KeepAgentsOut`, `LetAgentsIn`, `PickAgentsFolder`, `ResetAgentsList`.
- Backend and secrets: `SetSetting`, `ReplaceSecret`, `KeepSecret`, `RemoveSecret` (each names a [[FieldId]]), `TestEmbedder`, `RefreshEmbedModels`, `ConnectRemote`, `UseLocalBackend`, `ForgetRemote`, `CancelEmbedJob`.
- Housekeeping: `Reconnect`, `Sync`, `CheckUpdates`, `InstallUpdate`, `OpenLogs`, `OpenDataFolder`, `ForgetRepo`.

An action sits in a [[Span]] link, a row or its aside button, a button, a choice, a switch or an alert button. The doc view returns it to the app, and `run_action` and `run_settings_action` in [[codelore-app]] match on it. A toast can carry one too: the [[Toasts Module]] hands it back when its button or its Windows notification is clicked.

## Items

Declared as `pub enum Action`.

## Depends on

- [[Proposal Review Module]] — uses `Mode`
- [[Count]] — uses `Count`
- [[MotionPref]] — uses `MotionPref`
- [[Category]] — uses `Category`
- [[FieldId]] — uses `FieldId`

## Used by

- [[Doc View Module]] — from `LinkedLine`, `OnAction`, `choices_row`, `draw_setting`
- [[Doc Module]] — from `Aside`, `Choice`, `Press`, `Row`
- [[codelore-app]] — from `run_action`, `run_action_with`, `run_agent_settings_action`, `run_settings_action`
- [[Toasts Module]] — from `Notice`, `route`
- [[Doc]] — from `actions`, `of_line`
- [[Controls Module]] — from `secret_control`
- [[Live Module]] — from `HitTarget`
- [[Settings Pages Module]] — from `review_step`

## Tested by

5 tests inline in `crates/codelore-app/src/doc.rs`.

- `crates/codelore-app/src/doc_view/tests.rs`
- `crates/codelore-app/src/live/tests/home.rs`
- `crates/codelore-app/src/live/tests/mod.rs`
- `crates/codelore-app/src/settings_pages/tests/backend.rs`
- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app doc::
cargo test -p codelore-app doc_view::tests::
cargo test -p codelore-app live::tests::home::
cargo test -p codelore-app live::tests::
cargo test -p codelore-app settings_pages::tests::backend::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The tests in this file read pages through `Doc::actions`. They hold that actions come out in page order, with the actions of a row's aside buttons after the row's own, in the order the buttons were added, and that a link to a symbol carries the symbol action with the full name.

The page tests hold which actions a page offers. Home offers to open a project, to keep agents out or let them in, and to remove it, and offers no switch for a folder kept by an entry above it or inside it. The offline, file, symbol and search pages offer the right way back or forward. A row of the waiting page opens its note, and its alert leads to the Repositories settings. An empty review page offers no button. The settings pages give every switch the state its click asks for, and a locked control or a backend on another machine offers nothing to change. A select whose choice goes to the backend never takes typing. `review_step` saves Ask and Auto at once, only arms Approve everything, and saves it only after its warning.

Row identity in the drawing code follows what a row does: two rows with `OpenRepo` keep their keys when one is removed.

Left open: no test here runs an action in the app. `run_action` and `run_settings_action` are not reached, so a variant handled wrongly, or not at all, fails no test.

## Gotchas

- `Action` derives `PartialEq`, so tests compare whole actions, as the page tests do with `Doc::actions`.
- A new variant needs handling where the app runs actions, in `run_action` or `run_settings_action`. Check both.
- `SetSetting` with no value means "put the setting back to its default", not "set it to empty".
- The `bool` variants carry the state the click asks for, so a switch row builds the opposite of what it shows.
- `AgentsOpen` and `AgentsClose` write small files in the data folder. The MCP bridge reads them at each call, so a change reaches running agents without a restart.
- A select with typeahead runs the action of each choice it finds, one per key. Actions chosen that way must act at once and be safe to run twice; `SetSetting` goes to the backend and is not.
- `ForgetRepo` takes a repository off the list only. Its folder and wiki stay.
- `KeepAgentsOut` covers the folder and everything below it.
- `OpenRepo` is run by a click on a Home row and by Enter in Home's search, which opens the highlighted row of the filtered list.
- `Doc::actions` leaves out the action of a locked switch, select or secret, and of a disabled button, since they offer nothing to do.

## See also

- [[_index]]
- [[Doc Module]]
