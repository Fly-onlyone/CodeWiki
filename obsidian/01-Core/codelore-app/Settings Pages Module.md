---
tags: [core, codelore-app, module]
---

# Settings Pages Module

> The pages of the Settings: one for each `Category`, built from what the app knows and from what the backend says about its own settings (`GET /v1/settings`).

## What it does

This module builds the content of each Settings page as a [[Doc]]: Appearance, Semantic search, Backend, Repositories, Updates, Keyboard and Diagnostics. It mixes two sources: what the app itself knows (theme, zoom, autostart) and what the backend reports about its own settings. Because a page is plain data, tests read it without opening a window. The drawing and the clicks are handled in [[Settings View Module]].

## Source

- `crates/codelore-app/src/settings_pages.rs` — module `codelore_app::settings_pages`

## How it works

`page` picks a builder for the category. The caller fills a `Model`, a bundle of everything the pages read: the theme list, backend settings once they arrive, news beside each field, the embedding job, the kept-folder list and the agent switches. Each builder returns blocks: cards, switches, selects, text fields and secret fields.

The Appearance page holds the cards Theme, Motion, Zoom, Tabs, Sidebar and Startup. The Tabs card has a second switch, "Open notes in a new tab", locked until tabs are on. The Repositories page lists the registered folders, then these cards:

- Auto explaining: a switch, and while it is on a select for how many notes a session explains.
- Proposal review: who decides proposals. `review_step` turns a chosen action into a step. Choosing Approve everything only arms it, which shows a red warning with a "Turn on anyway" button. Only that confirmation saves it.
- Agents and the project list: the switches for opening and closing projects.
- Agents and edits: a switch for the wiki facts given before an edit.
- The folders kept from coding agents.

The Keyboard page is a fixed table of chords and actions, written by hand in `keyboard`. It lists Ctrl+Tab (next tab) and Ctrl+Shift+Tab (previous tab).

Fields that belong to the backend go through `field` or `secret`. Both call `lock`, which says why a setting cannot be changed here: the backend is on another machine, it takes its settings from its environment only, or an environment variable sets that value. `secret` adds a fourth: a backend that cannot save keys says to set the variable instead.

The search page picks a provider, then `server_rows` shows its address, key, model and how to start the server. `job` reports the embedding job. Until settings are read, `without_settings` shows a loading line or the read error.

## Items

- `pub enum Tested` — where a test of a provider stands.
- `pub struct KeptFolder` — A folder on the list of those kept from coding agents. Whether it still exists is looked up when the list is read, never while a page is drawn: a folder on a share that is offline can take long to answer.
- `pub struct Model<'a>` — everything the pages read.
- `pub fn page(category: Category, model: &Model) -> Doc` — the page of `category`.
- `fn card(title: &str, body: Vec<Block>) -> Block` — private function, returns `Block`; called by `agent_facts_card`, `agent_projects_card`, `agents_card`, `appearance` and 11 more.
- `fn appearance(model: &Model) -> Vec<Block>` — private function, returns `Vec<Block>`; called by `page`.
- `fn tabs_card(model: &Model) -> Block` — whether the app has tabs, and where a note the user opens goes.
- `fn without_settings(model: &Model) -> Vec<Block>` — what a page that needs the backend's settings shows without them.
- `fn lock(model: &Model, settings: &Value, entry: &Value) -> Option<String>` — why the setting `entry` describes cannot be changed here, when it cannot.
- `fn entry(settings: &Value, id: FieldId) -> &Value` — private function, returns `&Value`; called by `field`, `lock`, `model_rows`, `secret` and 1 more.
- `fn field(model: &Model, settings: &Value, id: FieldId, label: &str, help: &str) -> Block` — private function, returns `Block`; called by `entry`, `model_rows`, `select`, `server_rows`.
- `fn secret(model: &Model, settings: &Value, id: FieldId, label: &str, help: &str) -> Block` — private function, returns `Block`; called by `server_rows`.
- `provider` — A select over the `options` the backend lists for `section.provider`.
- `fn remote_notice(model: &Model) -> Option<Block>` — said at the top of a page whose settings belong to another machine.
- `fn repositories(model: &Model) -> Vec<Block>` — private function, returns `Vec<Block>`; called by `page`.
- `fn auto_explain_card(model: &Model) -> Block` — the switch that lets coding agents explain waiting notes on their own, and, while it is on, how many.
- `pub enum ReviewStep` — what a choice in the proposal review select does, apart from the files and the window: the app applies it.
- `pub fn review_step(current: Mode, armed: bool, action: &Action) -> Option<ReviewStep>` — what `action` asks of the proposal review setting while `current` is in effect; `None` for an action that is not about it. Approve everything is saved only by its confirmation, and only while its warning is showing (`armed`): a confirmation without the warning saves nothing.
- `fn proposal_review_card(model: &Model) -> Block` — who decides the proposals of the wiki. Approve everything shows its warning with a second button while it is chosen but not yet saved, and an alert while it is in effect.
- `fn updates(model: &Model) -> Vec<Block>` — the version, what the last check found, and whether the app checks by itself.

And 13 more items.

Submodules: [[Backend Page Module]], [[Embedder Module]].

## Depends on

- [[Doc]] — uses `Doc`, `actions`, `fields`, `flat`
- [[Doc Module]] — uses `Choice`, `chip`, `code`, `new`
- [[Zoom Module]] — uses `DEFAULT`, `LEVELS`, `label`
- [[Agent Projects Module]] — uses `CLOSE_DEFAULT`, `OPEN_DEFAULT`
- [[Auto Explain Module]] — uses `DEFAULT`, `PRESETS`
- [[Backend Page Module]] — uses `backend`, `job_runs`
- [[Update Module]] — uses `State`, `describe`
- [[MotionPref]] — uses `ALL`, `MotionPref`

## Used by

- [[Embedder Module]] — from `embedder_name`, `lists`, `model_rows`, `search`
- [[codelore-app]] — from `run_agent_settings_action`, `settings_doc`
- [[Settings View Module]] — from `State`, `test_line`
- [[Backend Page Module]] — from `backend`
- [[Agents Module (settings_view)]] — from `read_agents_off`

## Tested by

46 tests in `crates/codelore-app/src/settings_pages/tests/backend.rs` and `crates/codelore-app/src/settings_pages/tests/mod.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app settings_pages::tests::backend::
cargo test -p codelore-app settings_pages::tests::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The tests build each page from a `Model` filled by hand and read the resulting `Doc` as words, actions and fields. No window and no backend are involved. They hold what a user can do on each page:

- Every category has a page under its own name, and each page offers its controls: every theme, animation and zoom choice, the switches for startup, last repository, remembered sidebar folders, background graph, tabs, auto explaining and the two agent switches. The notes-per-session select appears only while auto explaining is on, and keeps a stored count that is no preset.
- Typeahead is on only in selects whose choice stays on this machine.
- Locks: a value set by the environment, a backend on another machine, a backend that cannot save keys, and an environment backend variable that wins over a saved one. A locked control shows why and offers no action. Error reports cannot be switched where the build or the environment decides.
- Secrets show only their end, and can be replaced or removed.
- Semantic search: the embedders with a test and a sync, only the rows of the chosen server, the models a server lists, the warning for an unlisted model, and the job card for running, failed and finished jobs.
- Repositories, kept folders (list, empty, broken list with reset, missing folder), updates, diagnostics, and the keyboard page, which must hold a fixed list of chord and action lines, the tab keys included.

Not protected: how a page looks, and the clicks that run these actions, which belong to the view. The keyboard test checks the page against its own hand-written list, not against the bindings in `main.rs`, so a binding added without the page goes unnoticed. A real backend answer is never loaded; the settings are hand-written JSON.

## Gotchas

- A page that needs backend settings shows only a loading line or an error until they arrive.
- Start with Windows is locked for a copy not installed, since a build run from `target` would leave Windows a program the next build replaces.
- "Open notes in a new tab" shows as off and locked while tabs are off, whatever its saved value is.
- The two agent switches are not backend settings. The app reads and writes them as small files in the data folder, and the MCP bridge reads them at every call. Opening is on by default, closing is off. With opening off, agents' tools answer only in projects already in the list.
- A notes-per-session count in the file that is not one of the presets is still offered, placed by size, so the select never loses the current value.
- Typeahead (typing on a closed select chooses) is set only for Theme, Zoom, App log level and Notes per session, whose actions take effect at once in this process. A select whose choice goes to the backend keeps it off, and so does Who decides proposals, so that a stray key never picks Approve everything.
- Approve everything is saved only by `ProposalReviewConfirmed` while the warning shows; `review_step` returns nothing for the confirmation otherwise.
- The kept-folder list never checks whether a folder exists while drawing, because a folder on an offline share can answer slowly.
- Secrets are never shown again once saved; only a hint is.
- The log level select is locked when an environment variable fixes it. The page names the variable that set it: `CODELORE_LOG`, or the legacy `CODEWIKI_LOG`.
- The Keyboard page is a hand-written table. A key bound in `init_app` in `main.rs` does not show there until a row is added.

## See also

- [[_index]]
- [[codelore-app]]
