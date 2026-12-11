---
tags: [core, codewiki-app, module]
---

# Backend Page Module

> The Backend category, and the embedding job the Search category shows.

## Source

- `crates/codewiki-app/src/settings_pages/backend_page.rs` — module `codewiki_app::settings_pages::backend_page`

## How it works

1. `search` in [[Embedder Module]] calls `job_runs`.
2. `search` in [[Embedder Module]] calls `belongs_to`.
3. `page` in [[Settings Pages Module]] calls `backend`. `backend` calls `text`, then `code`, then `Press::new` (all in [[Doc Module]]), then `card` in [[Settings Pages Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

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

- [[Settings Pages Module]] — from `a_failed_job_says_why`, `a_running_job_shows_how_far_it_is_and_can_be_cancelled`, `page`
- [[codewiki-app]] — from `take_embed_job`
- [[Embedder Module]] — from `search`
- [[Settings View Module]] — from `job_ended`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
