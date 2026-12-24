---
tags: [core, codelore-app, module]
---

# Status Module

> What the app says about itself in the tray: what the backend is doing and whether an agent is using it.

## What it does

The backend answers `GET /v1/status` with what it is doing: which wikis it updates, when an agent's MCP bridge last called, the embedding job, which review proposals wait, and `notes_rev`, a count of every change to the wikis' notes. This module reads that answer and puts it into the words of the tray tooltip and the first rows of the tray menu. It hands the proposal counts and ids to [[Review Module]], which decides what is news. It also judges a note that the app's own list offered and the backend did not find: was that a deleted file, a click before the poll, or a defect? Every function depends only on its arguments, so it can be tested without a backend or a tray.

## Source

- `crates/codelore-app/src/status.rs` — module `codelore_app::status`

## How it works

`parse` reads the body into a `Backend`: repositories being updated, how long ago the MCP bridge last called, the embedding job text, proposal counts (`proposals`), the ids of the waiting proposals (`pending`), `notes_rev`, and how many calls of note-writing agents wait for their turn (`waiting_calls`, 0 from an older backend). Ages are computed from the backend's own `now`, so a backend on another machine gives the same result.

The tray words come from small functions. `state_text` says what the app is doing: its own busy label first, then Backend not running, then Idle or Updating wiki. `state_with_job` swaps Idle for the embedding job text. `state_with_calls` swaps Idle for a line that says agent calls wait, so that the backend does not look broken. `mcp_text` says active when a bridge called within five minutes, else idle with the age. `tooltip` joins app name, repository, state and MCP into one line; when it is too long, only the repository name is shortened. `rises` lists repositories whose proposal count went up.

A note that the list offered but the backend does not find is told by `is_no_such_note`, which checks the backend's message. The app then reads the list and the status again and calls `missing`:

- `FileGone` when the new list still has the note: its file was removed outside CodeLore.
- `Unannounced` when the list lost the note while `notes_rev` stood still. Nothing told the app, so this is a defect.
- `BeforeThePoll` in every other case: the click came before the poll read the list again.

Only `Unannounced` is reported as an error. When the list read again differs from the one shown, a sync ran, so `answered_by_sync` says the not-found line is out of date and the app clears it.

## Items

- `const ACTIVE_FOR: u64` — an agent's MCP bridge that called within this many seconds is "active".
- `pub const TOOLTIP_UNITS: usize` — the longest tooltip Windows shows, in UTF-16 units: the field holds 128 with its end mark.
- `pub struct Backend` — what the backend last said it is doing.
- `pub fn is_no_such_note(message: &str) -> bool` — whether the backend's answer to a request says that the wiki has no note of the name asked for, or that the note's file is gone: both start with the same words (`cl_wiki::query`).
- `pub fn answered_by_sync(error: Option<&str>, list_changed: bool) -> bool` — whether the error shown above the page is out of date: it says that a note was not found and that a sync will put the wiki right, and the note list that was just read again differs from the one shown, so a sync ran. Any other error stays until the user acts.
- `pub enum Missing` — why a note that the app's own list offered was not found, judged once the list and the status were read again.
- `pub fn missing(listed: bool, list_rev: Option<u64>, now: Option<u64>) -> Missing` — judge a note the app listed and the backend did not find. `listed` says whether the list read again still has it, `list_rev` is the `notes_rev` the app knew when it asked for the list it showed, and `now` the one the backend answers after the new list was read.
- `pub enum Bridge` — when an agent's MCP bridge last called the backend.
- `pub fn parse(body: &Value) -> Backend` — read the body of `GET /v1/status`. Times are ages by the backend's own clock (`now`), so that a backend on another machine with another clock reads the same.
- `rises` — the repositories whose count of waiting proposals went up from `before` to `after`: each with its id, its new count and how much it rose, by id. Only a repository in both counts; with no `before`, which is the first answer, there is nothing to compare and so no rise.
- `fn model_job_text(job: &Value) -> Option<String>` — what the embedding job is doing, in a few words; `None` when none runs. An older backend says nothing of it.
- `pub fn state_with_job(state: String, model_job: Option<&str>) -> String` — the state the tray shows: what `state_text` says, except that a backend that would be idle but for its work on a model says that work.
- `pub fn state_with_calls(state: String, waiting: u64) -> String` — the state the tray shows while calls of agents wait for their turn: a backend that would be idle but for them says that it is busy, so that it does not look broken.
- `fn ago(seconds: u64) -> String` — an age in the largest unit that fits: "just now", "12 min ago", "3 h ago", "2 days ago".
- `pub fn mcp_text(bridge: Bridge) -> String` — what follows "MCP:" in the tooltip and the menu.
- `pub const BACKEND_BUSY: &str` — what the tray says while the backend in use is busy: it runs, but does not answer in time.
- `state_text` — what the app and its backend are doing, in a few words. `busy` is what the app itself is waiting for, as its toolbar says it. `updating` names the repositories whose wiki the backend is updating: the open one is `current`, any other is named.
- `pub fn tooltip(repo: Option<&str>, state: &str, mcp: &str) -> String` — the tooltip of the tray icon: `CodeLore - <repo> - <state> - MCP: <mcp>`, at most `TOOLTIP_UNITS` long, with `CodeLore Dev` in a development build (`cl_core::APP_NAME`). The repository's name comes first and is what gets shortened when the whole does not fit, so that the state and the MCP status stay readable.
- `pub fn cut_utf16(text: &str, units: usize) -> String` — the start of `text` that fits in `units` UTF-16 units, never ending in the middle of a character.

## Depends on

- [[cl-core]] — uses `APP_NAME`

## Used by

- [[codelore-app]] — from `AppView`, `note_not_found`, `open_note_as`, `reload_note_list`
- [[Review Module]] — from `news`
- [[Tray Module]] — from `tooltip`

## Tested by

14 tests inline in `crates/codelore-app/src/status.rs`.

- `crates/codelore-app/src/app/tests.rs`
- `crates/codelore-app/src/review/tests.rs`

```sh
cargo test -p codelore-app status::
cargo test -p codelore-app app::tests::
cargo test -p codelore-app review::tests::
```

## What the tests protect

Every function here is pure, so the unit tests inside `crates/codelore-app/src/status.rs` feed hand-written JSON and strings and compare the exact words. They hold:

- Reading the status body: times become ages by the backend's own clock, and a body of the wrong shape names nothing. Fields from an older backend stay empty, and a `notes_rev` of zero is kept.
- Proposals: counts and ids are read per repository, and entries of the wrong shape are dropped.
- `rises`: only a repository known before and with a higher count is listed; the first answer is a baseline.
- The message of a missing note is told from a missing repository and from a backend that does not answer.
- `answered_by_sync` and `missing`: which verdict each combination gives.
- The embedding job is worded only for the embedding phase, and replaces Idle but no other state.
- Waiting agent calls are said in the singular or plural, and only in place of Idle.
- The bridge words, the state words, and the tooltip: only the repository name is shortened, to exactly the limit, and a cut never splits a character.

The tests in `crates/codelore-app/src/review/tests.rs` reach `rises` through `news`. They hold that rises in the open repository are no news while the app's own work runs, and that what the app loaded itself is the baseline. `crates/codelore-app/src/app/tests.rs` checks nothing about the status words.

Unprotected: that the app calls these at the right time, how often the status is polled, and the real tray.

## Gotchas

- The tooltip limit is 127 UTF-16 units, not characters or bytes. Windows holds 128 with its end mark.
- With no earlier count, `rises` returns nothing, so the first answer never counts as news.
- A count that rises misses a proposal that replaced another. That is why `pending` carries the ids.
- An older backend may omit fields. Each maps to a safe default.
- `missing` leans to the harmless verdict: with no `notes_rev` on either side the answer is `BeforeThePoll`, never `Unannounced`.
- A backend that restarted counts `notes_rev` from zero again, which reads as a change.
- `is_no_such_note` matches the backend's wording (`not found: note '`). A change to that message in `cl_wiki::query` breaks the match.
- `state_with_job` and `state_with_calls` change only the exact state Idle, so the one applied first wins.

## See also

- [[_index]]
- [[codelore-app]]
