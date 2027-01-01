---
tags: [integration]
---

# serde_json

> External crate `serde_json`, imported by 47 source files.

## What it does

`serde_json` reads and writes JSON. In the desktop app it is the common language with the backend server: every answer from the server arrives as JSON, and the app keeps it as a loose `Value` instead of fixed structs. Pages such as the hotspot list, the search results, the review queue, the tests page and the settings pages read the fields they need straight from the `Value`. The same crate reads the backend's status poll, builds the small line that a second launch of the app sends to the running one, and reads the bundled theme files.

## Used for

Imported by 47 source files. Main users:

- [[Live Module]] — imports `Value`, `json`
- [[Review Module]] — imports `Value`, `json`
- [[Settings Pages Module]] — imports `Value`, `json`
- [[Tools Module]] — imports `Value`, `json`
- [[cl-embed]] — imports `Value`, `json`
- [[cl-server]] — imports `Value`, `json`
- [[codelore-mcp]] — imports `Value`, `json`
- [[Activity Module]] — imports `Value`, `json`

## Configuration

- `crates/cl-client/Cargo.toml`, `crates/cl-embed/Cargo.toml`, `crates/cl-index/Cargo.toml`, and 8 more — declare the dependency: version `1`, locked `1.0.157`
- `crates/cl-core/Cargo.toml` — declares the dependency: version `1.0.154`, locked `1.0.157`

## Wire-up

The app asks the backend over HTTP and gets a `Value`. A page function then reads fields by name, for example `value["nodes"].as_array()`. The functions in `crates/codelore-app/src/live.rs`, `crates/codelore-app/src/pages.rs`, `crates/codelore-app/src/review.rs` and `crates/codelore-app/src/settings_pages.rs` take a `&Value` and return a page or a list of rows. `GraphData::from_json` builds the graph from the layout. `plain_snippet` turns the links of a search snippet into their words.

`status::parse` reads `GET /v1/status`: the repositories being updated, the age of the last bridge call by the backend's own clock, the embedding job, the waiting proposals as counts (`proposals`) and as ids (`pending`), `notes_rev`, and how many agent calls wait their turn (`note_calls`). `take_notes_rev` compares `notes_rev` with `rev_seen`. When it differs, and the app is not idle, it calls `load_waiting` and `reload_note_list`. The queue of waiting notes is a `Value` in `AppView::waiting`; `None` means it has not been read yet. If the new note list differs and the line above the page says a note was not found, that line is cleared, because a sync has answered it.

The review queue is read from JSON too. `pending` keeps the proposals whose `status` is `pending` and gives each a `Kind` from its `kind` text: `agent`, `retire`, or anything else as a sync. `held_in` reads an optional `held` object. `retire_notes` reads the paths under `proposal.retire`.

Writing goes the other way with `json!`. Approving the open retire proposal sends `{"keep": [...]}` to its own route, also with others selected. Any other single decision sends an empty object, and several go in one `decide_proposals` call. The settings view sends `{section: {field: value}}` through `change`, and a secret's value is `{"set": ...}` or `{"remove": true}`.

`Reference::from_json` parses the reference theme files. The [[Instance Module]] uses `json!` for one line per launch request: `encode` adds a protocol number, a token, the repo, the view and the tray flag.

## Auth mode

`serde_json` has no sign-in of its own. Some of the JSON it reads and writes holds tokens and keys.

The backend publishes its address, token and process id in `backend.json`, and the client reads them from there. The token of a backend saved in the app's settings is in `remote.json`, and API keys for embedding servers are in `settings.json`. Both are stored encrypted, with only the last characters readable.

The line one launch of the app sends to the running one carries another token. `new_token` makes it from the randomly seeded hashers of the standard library: 128 bits. The running app writes it to `instance-<key>.txt` in the settings folder, with its port and process id. So it shows that the sender is a launch that can read that folder, nothing more. A line with another token or protocol number gets the answer `no`. See [[Instance Module]].

## Gotchas

- Reading a `Value` by index never panics. A missing field gives `Null`, and `as_str` on `Null` gives `None`. Code must pick a default on purpose. A renamed server field then shows as empty text, not as an error. An older backend sends no `behind_edited`, `incomplete` or `claimed`, so those stats are left out or read as 0.
- `as_u64` returns `None` for a negative or fractional number.
- A non-list where a list is expected reads as empty, with no error.
- `number` prints any value that is not `Null` with `to_string`, so a string shows with its quotes.
- A search hit of a kind the app does not open gives `None` from `hit_target` and is skipped.
- `GraphData::from_json` drops edges that are out of range or point at themselves.
- A proposal with no `kind` is read as a sync's. One with no `id` or `note_path` is left out. An empty `held` object reads as held by "The reviewer", with "no reason was given".
- A status answer that omits a repository keeps what the app knew of it.
- `changes_the_embedder` checks section names. A new settings section that affects the embedder must be added to it.
- `decode` returns `None` for a bad line. The running app logs a warning and answers `no`; the launch retries for ten seconds, then runs by itself.
- A setting sent to the backend is answered later, so its select must not choose by typing. Only selects whose choice stays on this machine set `typeahead`.
- A setting is locked when the backend runs elsewhere, reports `writable` false, or an environment variable sets it. A secret is also locked when `secrets` is `env_only`.
- The agent switches are not in the `PUT /v1/settings` body. The app saves them as files.
- `Reference::from_json` panics on an invalid reference theme.

## See also

- [[_index]]
