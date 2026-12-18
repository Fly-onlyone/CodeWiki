---
tags: [core, codewiki-app, module]
---

# Status Module

> What the app says about itself in the tray: what the backend is doing and whether an agent is using it.

## What it does

The backend answers `GET /v1/status` with what it is doing: which wikis it updates, when an agent's MCP bridge last called, the embedding job, and which review proposals wait. This module reads that answer and puts it into the words of the tray tooltip and the first rows of the tray menu. It also hands the proposal counts and ids to [[Review Module]], which decides what is news. Every function depends only on its arguments, so the words can be tested without a backend or a tray.

## Source

- `crates/codewiki-app/src/status.rs` — module `codewiki_app::status`

## How it works

`parse` reads the body into a `Backend`: repositories being updated, how long ago the MCP bridge last called, the embedding job text, proposal counts per repository (`proposals`), the ids of the waiting proposals per repository (`pending`), and a notes revision number. Ages are computed from the backend's own `now`, so a backend on another machine with a different clock gives the same result. A field an older backend does not send stays `None`. `pending` is `None` from a backend that only counts (0.7.0 and older). The ids tell what a count cannot: a proposal that took the place of another.

The tray words come from small functions. `state_text` says what the app is doing: its own busy label first, then Backend not running, then Idle or Updating wiki (naming the repository when it is not the open one). `state_with_job` swaps Idle for the embedding job text. `mcp_text` says active when a bridge called within five minutes, else idle with the age from `ago`.

`tooltip` joins app name, repository, state and MCP into one line. When it is too long, only the repository name is shortened, with an ellipsis, so state and MCP stay readable. `cut_utf16` cuts by UTF-16 units and never inside a character.

`rises` compares two proposal counts and lists repositories whose count went up. [[Review Module]] uses it when the backend sends no ids.

## Items

- `const ACTIVE_FOR: u64` — an agent's MCP bridge that called within this many seconds is "active".
- `pub const TOOLTIP_UNITS: usize` — the longest tooltip Windows shows, in UTF-16 units: the field holds 128 with its end mark.
- `pub struct Backend` — what the backend last said it is doing.
- `pub fn is_no_such_note(message: &str) -> bool` — whether the backend's answer to a request says that the wiki has no note of the name asked for, or that the note's file is gone: both start with the same words (`cw_wiki::query`).
- `pub enum Missing` — why a note that the app's own list offered was not found, judged once the list and the status were read again.
- `pub fn missing(listed: bool, list_rev: Option<u64>, now: Option<u64>) -> Missing` — judge a note the app listed and the backend did not find. `listed` says whether the list read again still has it, `list_rev` is the `notes_rev` the app knew when it asked for the list it showed, and `now` the one the backend answers after the new list was read.
- `pub enum Bridge` — when an agent's MCP bridge last called the backend.
- `pub fn parse(body: &Value) -> Backend` — read the body of `GET /v1/status`. Times are ages by the backend's own clock (`now`), so that a backend on another machine with another clock reads the same.
- `rises` — the repositories whose count of waiting proposals went up from `before` to `after`: each with its id, its new count and how much it rose, by id. Only a repository in both counts; with no `before`, which is the first answer, there is nothing to compare and so no rise.
- `fn model_job_text(job: &Value) -> Option<String>` — what the embedding job is doing, in a few words; `None` when none runs. An older backend says nothing of it.
- `pub fn state_with_job(state: String, model_job: Option<&str>) -> String` — the state the tray shows: what `state_text` says, except that a backend that would be idle but for its work on a model says that work.
- `fn ago(seconds: u64) -> String` — an age in the largest unit that fits: "just now", "12 min ago", "3 h ago", "2 days ago".
- `pub fn mcp_text(bridge: Bridge) -> String` — what follows "MCP:" in the tooltip and the menu.
- `state_text` — what the app and its backend are doing, in a few words. `busy` is what the app itself is waiting for, as its toolbar says it. `updating` names the repositories whose wiki the backend is updating: the open one is `current`, any other is named.
- `pub fn tooltip(repo: Option<&str>, state: &str, mcp: &str) -> String` — the tooltip of the tray icon: `CodeWiki - <repo> - <state> - MCP: <mcp>`, at most `TOOLTIP_UNITS` long, with `CodeWiki Dev` in a development build (`cw_core::APP_NAME`). The repository's name comes first and is what gets shortened when the whole does not fit, so that the state and the MCP status stay readable.
- `pub fn cut_utf16(text: &str, units: usize) -> String` — the start of `text` that fits in `units` UTF-16 units, never ending in the middle of a character.

## Depends on

- [[cw-core]] — uses `APP_NAME`

## Used by

- [[codewiki-app]] — from `AppView`, `note_not_found`, `open_note_as`, `take_status`
- [[Review Module]] — from `news`
- [[Tray Module]] — from `tooltip`

## Tested by

12 tests inline in `crates/codewiki-app/src/status.rs`.

```sh
cargo test -p codewiki-app status::
```

## What the tests protect

Every function here is pure, so the tests feed hand-written JSON and strings and compare the exact words. They hold:

- Reading the status body: times become ages by the backend's own clock, a call ahead of that clock reads as just now, no bridge call is `Never`, and a body of the wrong shape names nothing. Missing fields from an older backend stay `None`, and a revision number of zero is kept.
- Proposals: counts are read per repository, a count that is no number is dropped, and the ids are read as sets with entries that are no list or no id dropped. A backend that only counts gives no ids.
- `rises`: only a repository known before and with a higher count is listed, the first answer is a baseline, and a fall or a new repository is no rise.
- The embedding job is worded only for the embedding phase, and other phases say nothing. It replaces Idle in the tray state but never another state.
- The bridge words: active up to five minutes, then idle with an age in minutes, hours or days, and the words for never, old backend and unknown.
- The state words, including the app's own busy label coming first and how updates of the open or other repositories are named.
- The tooltip: full form with and without a repository, only the repository name is shortened, with an ellipsis, to exactly the limit, one unit over is enough to shorten, and a cut never splits a character, also for characters that take two units.

Not protected: that the app calls these at the right time, how often the status is polled, and the real tray. The limit is checked against the code's own constant, so a wrong constant would pass.

## Gotchas

- The tooltip limit is 127 UTF-16 units, not characters or bytes. Windows holds 128 with its end mark.
- With no earlier count, `rises` returns nothing, so the first answer never counts as news. A repository present in only one of the two counts is also skipped.
- A count that rises misses a proposal that replaced another. That is why `pending` carries the ids.
- An older backend may omit proposals, ids, bridge or job fields. Each maps to a safe default (unknown, no counts).
- The proposal counts and ids can lack repositories the backend did not count in time on slow storage.
- A bridge call that the backend's clock puts in the future reads as just now.

## See also

- [[_index]]
- [[codewiki-app]]
