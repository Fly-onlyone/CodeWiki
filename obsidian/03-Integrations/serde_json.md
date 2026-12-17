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

The app asks the backend over HTTP and gets a `Value`. A page function then reads fields by name, for example `value["nodes"].as_array()`. The functions in `live.rs`, `pages.rs`, `review.rs` and `settings_pages.rs` take a `&Value` and return a page or a list of rows. Home is the exception: `home_page` takes a typed `HomeInput` of projects the app already knows, and its search (`home_matches`) works on that typed data, not on JSON. The graph module builds `GraphData` from JSON in `from_json`.

The crate root keeps several answers as loose `Value`s. `parse_repos` splits the repository list into present and missing folders. `take_status` parses the status poll with `status::parse`. The queue of waiting notes is stored as a `Value` in `AppView::waiting`; `None` means it has not been read yet.

Writing goes the other way with `json!`. The review view sends `{"keep": ...}` when a proposal is approved and an empty object otherwise. The settings view sends a change as `{section: {field: value}}`, where the value is `{"set": ...}` or `{"remove": true}`.

The theme files are JSON too. The `bundled_themes` module holds eight files that give the twelve bundled themes. Four of them (GitHub, Everforest, Solarized, Ayu) are the reference families (`REFERENCE`). `Reference::from_json` in `standard.rs` parses those four and averages the levels of each mode. A user's theme is then redrawn on those levels through `Map<String, Value>`. The contrast test in `mui.rs` also reads these files; it stays in the app because the themes are the app's.

The [[Instance Module]] uses `json!` to write one line of JSON per launch request. `encode` adds a protocol number, a token, the repo, the view and a tray flag. `decode` accepts a line only when the number and the token match.

Tests build sample answers with `json!`, so page functions can be checked without a running server.

## Auth mode

No sign-in. The token in the instance message is a random 128-bit value that proves the sender is a local copy of the app.

## Gotchas

- Indexing a `Value` never panics. A missing field gives `Null`, and `as_str` on `Null` gives `None`. Code must pick a default on purpose. A renamed server field then shows as empty text, not as an error. The sync page relies on this: an older backend sends no `behind_edited`, so its count is 0 and the stat is left out.
- `as_u64` returns `None` for a negative or fractional number, and `as_f64` accepts integers too.
- A page function given the wrong shape, such as a string where a list is expected, yields an empty page.
- A search hit of a kind the app does not open gives `None` from `hit_target` in `live.rs` and is skipped.
- `graph.rs` drops edges whose index is out of range or that point at themselves, so a bad answer cannot crash drawing.
- A change to the embedder section is detected by reading the settings body (`changes_the_embedder`), so a new field there needs the check kept in step.
- A `null` or missing `job` in the embedding job means no job.
- `decode` returns `None` for any bad line, so a wrong or old message is ignored without a log entry.
- A setting sent to the backend gets its answer later, so its select must not choose by typing. `settings_pages.rs` sets `typeahead` only on selects whose choice stays in the app. The proposal review select has none, so the dangerous choice is never picked by a key that happens to match.
- A setting is locked on a page when the backend runs elsewhere, reports `writable` false, or an environment variable sets it. A secret is also locked when `secrets` is `env_only`.
- The switches for agents (project list, facts hook, auto explaining) are not part of the `PUT /v1/settings` body. The app saves them as files in the data folder.

## See also

- [[_index]]
