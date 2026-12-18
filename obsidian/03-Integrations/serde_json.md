---
tags: [integration]
---

# serde_json

> External crate `serde_json`, imported by 44 source files.

## What it does

`serde_json` reads and writes JSON. In the desktop app it is the common language with the backend server: every answer from the server arrives as JSON, and the app keeps it as a loose `Value` instead of fixed structs. Pages such as the hotspot list, the search results, the review queue, the tests page and the settings pages read the fields they need straight from the `Value`. The same crate builds the small messages that two copies of the app send each other, and it reads the bundled theme files.

## Used for

Imported by 44 source files. Main users:

- [[Live Module]] — imports `Value`, `json`
- [[Review Module]] — imports `Value`, `json`
- [[Settings Pages Module]] — imports `Value`, `json`
- [[Tools Module]] — imports `Value`, `json`
- [[cw-embed]] — imports `Value`, `json`
- [[cw-server]] — imports `Value`, `json`
- [[Activity Module]] — imports `Value`, `json`
- [[Api Module]] — imports `Value`, `json`

## Configuration

- `crates/codewiki-app/Cargo.toml`, `crates/codewiki-mcp/Cargo.toml`, `crates/codewiki/Cargo.toml`, and 8 more — declare the dependency: version `1`, locked `1.0.157`
- `crates/cw-core/Cargo.toml` — declares the dependency: version `1.0.154`, locked `1.0.157`

## Wire-up

The app asks the backend over HTTP and gets a `Value`. A page function then reads fields by name, for example `value["nodes"].as_array()`. The functions in `live.rs`, `pages.rs`, `review.rs` and `settings_pages.rs` take a `&Value` and return a page or a list of rows. Home is the exception: `home_page` takes a typed `HomeInput`. `graph.rs` builds `GraphData` from JSON in `from_json`. In `live.rs`, `unlink` turns the `[[target]]` links of a search snippet into their words, also when the snippet starts inside a link.

The crate root keeps several answers as loose `Value`s. `parse_repos` splits the repository list into present and missing folders. `take_status` parses the status poll. The queue of waiting notes is a `Value` in `AppView::waiting`; `None` means it has not been read yet. When the status's `notes_rev` differs from `rev_seen`, `take_status` reads the waiting notes and `reload_note_list` reads the note list again. If the new list differs and the line above the page says a note was not found, that line is cleared, because a sync has answered it.

The review queue is read from JSON too. `pending` in `review.rs` keeps the proposals whose `status` is `pending` and gives each a `Kind` from its `kind` text: `agent`, `retire`, or anything else as a sync. `held_in` reads an optional `held` object. `retire_notes` reads the paths under `proposal.retire`.

Writing goes the other way with `json!`. The review view sends `{"keep": ...}` when a retire proposal is approved and an empty object otherwise. The settings view sends `{section: {field: value}}`, where a secret's value is `{"set": ...}` or `{"remove": true}`.

The theme files are JSON too: `Reference::from_json` in `standard.rs` parses the reference families. The [[Instance Module]] uses `json!` for one line per launch request: `encode` adds a protocol number, a token, the repo and the view; `decode` accepts a line only when number and token match.

## Auth mode

No sign-in. The token in the instance message is a random 128-bit value that proves the sender is a local copy of the app.

## Gotchas

- Indexing a `Value` never panics. A missing field gives `Null`, and `as_str` on `Null` gives `None`. Code must pick a default on purpose. A renamed server field then shows as empty text, not as an error. The sync page relies on this: an older backend sends no `behind_edited`, so the stat is left out.
- `as_u64` returns `None` for a negative or fractional number.
- A page function given the wrong shape, such as a string where a list is expected, yields an empty page.
- A search hit of a kind the app does not open gives `None` from `hit_target` and is skipped.
- `GraphData::from_json` drops edges whose index is out of range or that point at themselves, so a bad answer cannot crash drawing.
- A proposal with no `kind` is read as a sync's. One with no `id` or `note_path` is left out of the queue. A missing or `null` `held` means nobody held it; an empty `held` object reads as held by "The reviewer" with no reason.
- A change to the embedder section is detected by reading the settings body (`changes_the_embedder`), so a new field there needs the check kept in step.
- `decode` returns `None` for any bad line, so a wrong or old message is ignored without a log entry.
- A setting sent to the backend gets its answer later, so its select must not choose by typing. `settings_pages.rs` sets `typeahead` only on selects whose choice stays in the app.
- A setting is locked when the backend runs elsewhere, reports `writable` false, or an environment variable sets it. A secret is also locked when `secrets` is `env_only`.
- The agent switches (project list, facts hook, auto explaining) are not in the `PUT /v1/settings` body. The app saves them as files.

## See also

- [[_index]]
