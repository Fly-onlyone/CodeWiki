---
tags: [integration]
---

# serde_json

> External crate `serde_json`, imported by 31 source files.

## What it does

`serde_json` reads and writes JSON. In the desktop app it is the common language with the backend server: every answer from the server arrives as JSON, and the app keeps it as a loose `Value` instead of fixed structs. Pages such as the hotspot list, the search results, the review queue and the settings pages read the fields they need straight from the `Value`. The same crate builds the small messages that two copies of the app send each other.

## Used for

Imported by 31 source files. Main users:

- [[cw-embed]] — imports `Value`, `json`
- [[cw-server]] — imports `Value`, `json`
- [[Activity Module]] — imports `Value`, `json`
- [[Api Module]] — imports `Value`, `json`
- [[Ci Module]] — imports `Value`, `json`
- [[Embed Job Module]] — imports `Value`, `json`
- [[Graph Module (codewiki-app)]] — imports `Value`
- [[Guard Module]] — imports `Value`, `json`

## Configuration

- `crates/codewiki-app/Cargo.toml`, `crates/codewiki-mcp/Cargo.toml`, `crates/codewiki/Cargo.toml`, and 8 more — declare the dependency: version `1`, locked `1.0.154`
- `crates/cw-core/Cargo.toml` — declares the dependency: version `1.0.154`, locked `1.0.154`

## Wire-up

The app asks the backend over HTTP and gets a `Value`. A page function then reads fields by name, for example `value["nodes"].as_array()`. The functions in `live.rs`, `pages.rs`, `review.rs` and `settings_pages.rs` all take a `&Value` and return a page or a list of rows. The graph module builds `GraphData` this way in `from_json`. The settings pages read the settings answer by path and show a key's state (saved, unreadable) from it.

The crate root keeps several answers as loose `Value`s. `parse_repos` splits the repository list into present and missing folders. `take_status` parses the status poll with `status::parse`. The queue of waiting notes is stored as a `Value` in `AppView::waiting`; `None` means it has not been read yet.

Writing goes the other way with `json!`. The review view sends `{"keep": ...}` when a proposal is approved and an empty object otherwise. The settings view sends a change as `{section: {field: value}}`, where the value is `{"set": ...}` or `{"remove": true}`.

The theme files are JSON too. The `bundled_themes` module holds eight files that give the twelve bundled themes. Four of them (GitHub, Everforest, Solarized, Ayu) come dark and light and are the reference families (`REFERENCE`). `Reference::from_json` in `standard.rs` parses those four, reads the `themes` array of each, and averages the levels of each mode. A user's theme is then redrawn on those levels through `Map<String, Value>`. A bundled theme is returned unchanged.

The [[Instance Module]] uses `json!` to write one line of JSON per launch request. `encode` adds a protocol number, a token, the repo, the view and a tray flag. `decode` parses a line and accepts it only when the number matches and the token matches.

Tests build sample answers with `json!`, so page functions can be checked without a running server.

## Auth mode

No sign-in. The token in the instance message is a random 128-bit value that proves the sender is a local copy of the app.

## Gotchas

- Indexing a `Value` never panics. A missing field gives `Null`, and `as_str` on `Null` gives `None`. Code must pick a default on purpose, such as an empty string or zero. A renamed server field then shows as empty text, not as an error. The sync page relies on this: an older backend sends no `behind_edited`, so its count is 0 and the stat is left out.
- Numbers: `as_u64` returns `None` for a negative or fractional number, and `as_f64` accepts integers too.
- A page function given the wrong shape, such as a string where a list is expected, yields an empty page. The review queue's `pending` has a test for this.
- A search hit of a kind the app does not open gives `None` from `hit_target` in `live.rs` and is skipped.
- `graph.rs` drops edges whose index is out of range or that point at themselves, so a bad answer cannot crash drawing.
- The settings view sends a field as `{"set": value}` or `{"remove": true}`. A change to the embedder section is detected by reading that body (`changes_the_embedder`), so a new settings field in that section needs the check kept in step.
- The embedding job is kept as a loose `Value` (`job_in`, `job_ended`). A `null` or missing `job` means no job; the end of a job is found by comparing the phase before and after.
- `decode` returns `None` for any bad line, so a wrong or old message is ignored without a log entry.

## See also

- [[_index]]
