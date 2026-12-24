---
tags: [core, codelore-app, module]
---

# Backend Page Module

> The Backend category, and the embedding job the Search category shows.

## What it does

This module builds two parts of the settings window as lists of `Block`s, the app's description of a page. `backend` draws the Backend category: which backend the app is connected to, and a form for a backend in Docker or on another machine. `job` draws the embedding job (the run that turns notes into vectors for search by meaning), which the Search category in [[Embedder Module]] shows.

## Source

- `crates/codelore-app/src/settings_pages/backend_page.rs` — module `codelore_app::settings_pages::backend_page`

## How it works

`backend` makes two cards. The first, Connection, shows the address in use and a line on where it came from: started locally and stopped on close, named by `CODELORE_URL`, or saved in the settings. The second, Backend on another machine, holds the Address and Token fields and the buttons. Connect is the primary button. Use local backend shows only when the saved remote is the one in use. Forget shows when a remote is saved. All buttons are disabled while a check runs. The result of the last connect attempt (checking, connected, or an error) shows as an alert below the buttons.

`job` reads the job's JSON by its `phase`. While `embedding`, it gives a progress bar (documents done of total) and a Cancel button. `failed` gives an error alert with the reason. `cancelled` says what was embedded is kept. `done` gives an optional note and a warning listing the repositories that were left out. Any other phase gives nothing.

`job_runs` and `belongs_to` decide whether `search` shows the job at all: a running job always shows, a finished one only if it names the model now in use.

## Items

- `pub fn job_runs(job: &Value) -> bool` — whether an embedding job is under way.
- `pub(super) fn belongs_to(job: &Value, in_use: Option<&str>) -> bool` — whether a job that is over was the embedder's in use. After a change of embedder the last job is the old one's, and its word would be about a server no longer chosen. A job that names no model is shown.
- `pub(super) fn job(job: &Value) -> Vec<Block>` — what the embedding job that runs, or the last that ran, has to say.
- `pub(super) fn backend(model: &Model) -> Vec<Block>` — internal function, returns `Vec<Block>`; called by `page`.

## Depends on

- [[Doc Module]] — uses `code`, `disabled`, `new`, `primary`
- [[Settings Pages Module]] — uses `Model`, `card`
- [[Embedder Module]] — uses `in_use`
- [[Block]] — uses `Block`

## Used by

- [[codelore-app]] — from `take_embed_job`
- [[Settings Pages Module]] — from `page`
- [[Embedder Module]] — from `search`
- [[Settings View Module]] — from `job_ended`

## Tested by

- `crates/codelore-app/src/settings_pages/tests/backend.rs`

```sh
cargo test -p codelore-app settings_pages::tests::backend::
```

## What the tests protect

The tests build settings pages from a made-up model and read their words and actions.

On the Backend page they hold the address line and where it came from, the two fields, and which buttons show: only Connect with nothing saved, then Use local backend and Forget for a saved remote in use. A saved token shows only its end. A successful and a failed connect both show their result. With `CODELORE_URL` set, the fields are locked and Connect cannot be pressed.

For the embedding job they hold the progress line with a Cancel button, the reason of a failure, the word after a cancel, the note and the left-out repositories of a finished job, and silence when there is nothing to say. A finished job of another embedder is hidden, while a running one still shows.

Unchecked: the state while a connect is under way, the page with no backend connected, a saved token without a known end, and a job with a total of zero.

## Gotchas

- When `CODELORE_URL` is set, the Address and Token fields are locked and Connect is disabled, because the variable wins over anything saved.
- A finished job of an old embedder is hidden after the embedder changes. A job that names no model is always shown.
- The progress bar has no share while the total is zero, so it just moves.
- A saved token is never shown. The field only hints that one is saved, and leaving it empty keeps it.

## See also

- [[_index]]
- [[codelore-app]]
