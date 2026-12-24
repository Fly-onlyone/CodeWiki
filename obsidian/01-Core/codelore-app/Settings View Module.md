---
tags: [core, codelore-app, module]
---

# Settings View Module

> The Settings page as the app's view draws and runs it.

## What it does

This is the live Settings page: categories on the left, the chosen category's page on the right. The page content is a `Doc` built by [[Settings Pages Module]]. This module draws it and runs what the user does. It is drawn here, not in the cached page view, because text inputs and the open list of a select need their events to come through this view. A change takes effect at once. A switch, a select or a choice acts on its click. A typed field saves on Enter or when focus leaves it, and shows Saved or the reason it failed. The one exception is a backend on another machine: its address and token are checked together before use.

## Source

- `crates/codelore-app/src/settings_view.rs` — module `codelore_app::settings_view`

## How it works

`State` holds what the page remembers between frames: one text input per `FieldId`, what the backend last said each field holds, news beside each field, the open select menu (`OpenMenu`), the embedding job and models, the kept-folders list, and the switches of the agents' part.

`settings_frame` (in `frame.rs`) draws the page: the category list at the left, and at the right the category's `Doc` built by `settings_doc` and drawn by `doc_view::column`. Each category has its own scroll id, so a category starts at its top.

When a select is clicked, `open_settings_menu` stores its `SelectRequest` in an `OpenMenu`, with the select's own focus handle (`restore`), and moves the focus to the menu. `close_settings_menu` gives the focus back to that handle, not to the app's root.

`open_settings` shows the page, re-reads the kept-folder list, the auto explain files, the review mode and the agent switches (another program may change them), fills the remote address field, and loads the backend settings. On the Search category it also loads the embedding job and models. Moving between categories adds no history, so Back leaves Settings in one step.

`run_settings_action` runs the controls; the agents' actions go on to `run_agent_settings_action` in `agents.rs`. The log level is saved in the app's preferences. The auto explain switch and count, the review mode and the agent switches are saved to files in the data folder, not through the backend. Approve everything is first only armed.

A saved backend change is a `PUT /v1/settings` sent by `put_settings`. `settings_request` runs each request off the UI thread, and a successful answer also calls `backend_answered`, so a busy banner ends at once. While an embedding job runs, the app asks again every second. `connect_remote` checks a backend on another machine before it is used.

## Items

- `pub const LOG_LEVEL_PREF: &str` — the name the app's log level is saved under (`prefs.rs`).
- `const JOB_PAUSE: std::time::Duration` — how long the app waits before it asks again how far the embedding job is.
- `const NOTE_HOLD: std::time::Duration` — how long "Saved" stays beside a setting.
- `struct OpenMenu` — the list of a select that is open.
- `pub struct State` — what the Settings page remembers between frames.
- `fn shown_value(entry: &Value) -> String` — what a field shows for the setting `entry` describes: the value that is saved or that the environment gives. A default is not typed in; the input's placeholder stands for it.
- `fn test_line(result: Result<Value, String>) -> Tested` — the line a test of a provider left.
- `fn lists_themes(options: &[Choice]) -> bool` — whether the options of a select are the themes.
- `fn change(section: &str, field: &str, value: Value) -> Value` — the body of a `PUT /v1/settings` that changes one field.
- `fn changes_the_embedder(body: &Value) -> bool` — whether a change touches the embedder, after which the job the app last read may be out of date.
- `fn job_in(body: &Value) -> Option<Value>` — the job in the body of an answer from the job routes; `None` for `null`.
- `fn job_ended(before: Option<&Value>, after: Option<&Value>) -> bool` — whether a job that ran has ended: the settings are read again then.

Submodules: [[Agents Module (settings_view)]].

## Depends on

- [[Connection Module]] — uses `Backoff`, `EMBED_CAP`, `EMBED_FIRST`, `Sequence`
- [[FieldId]] — uses `ALL`, `FieldId`, `placeholder`, `secret`
- [[codelore-app]] — uses `AppView`, `settings_field_event`
- [[Agent Projects Module]] — uses `close_allowed`, `open_allowed`
- [[Auto Explain Module]] — uses `load`, `load_count`
- [[Proposal Review Module]] — uses `Mode`, `load`
- [[Settings Pages Module]] — uses `KeptFolder`, `Tested`
- [[Agent Facts Module]] — uses `allowed`

## Used by

- [[codelore-app]] — from `AppView`, `commit_settings_field`, `forget_saved_note`, `load_embed_job`
- [[Init Module]] — from `Parts`

## Tested by

7 tests inline in `crates/codelore-app/src/settings_view.rs`.

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app settings_view::
cargo test -p codelore-app app::tests::
```

## What the tests protect

The unit tests inside `crates/codelore-app/src/settings_view.rs` cover only the small pure functions of this module, with hand-written JSON. They hold:

- The job is what the backend names, or nothing: a null or a missing job gives none.
- The settings are read again only when a job that ran has ended, whether it finished or vanished. A job still running, a job already done, and no earlier job cause no re-read.
- A change of the embedder, or of an address, key or model that the embedder reads from, makes the app read the job and models again. An unrelated change, such as the log level, does not.
- A field shows a saved or environment value and never a default: the placeholder stands for a default.
- `test_line` words a provider test: the success line with name, vector size and time, the failure with the server's reason, a missing provider name, and a backend that did not answer.
- `change` makes the body of a `PUT /v1/settings` for exactly one field of one section, including remove and null values.

The app tests in `crates/codelore-app/src/app/tests.rs` check nothing about this page.

Unprotected: nearly all of the module. No test drives `open_settings`, `settings_frame`, `run_settings_action`, the agents' switches in `crates/codelore-app/src/settings_view/agents.rs`, the numbered questions (`Sequence`) that drop late answers, the retry of the model probe, `connect_remote`, or the drawing. These need a window and a backend, and are covered by app runs, not by these tests. A broken switch or a stale answer shown after a category change would not fail any test here.

## Gotchas

- Unsaved edits can keep the old page open: `open_settings` checks that the page really changed before it sets state.
- Questions to the embedding server are numbered (`Sequence`). Leaving the page, a new embedder, another backend and a hidden window each take a number, so a late answer or retry from before is dropped.
- The folder existence check runs once per read, never during drawing, because a folder on an offline share can answer slowly.
- The auto explain switch and count are read from files when the page opens, so a change by another program shows only after the page is opened again.
- The log level can be fixed by the environment. The page then shows it as locked, and the variable wins for that run: `CODELORE_LOG`, or the legacy `CODEWIKI_LOG`.
- Secret inputs are masked, and a saved secret is never shown again.
- A select's list must hand the focus back to the select that opened it (`OpenMenu::restore`). A select hears typed letters only while it has the focus, and a mouse press does not give it the focus.
- `NOTE_HOLD` (2.5 s) is how long "Saved" stays beside a setting. The wait goes through `mui::motion::scaled`, so a run with `CODELORE_MOTION_SCALE` keeps the note longer for a capture.
- `State::new` removes an old preference (model hint) left from a removed offer.

## See also

- [[_index]]
- [[codelore-app]]
