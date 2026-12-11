---
tags: [core, codewiki-mcp]
---

# Bridge

> `Bridge` struct defined in `codewiki_mcp::bridge` with 3 methods.

## Source

- `crates/codewiki-mcp/src/bridge.rs` — definition of `Bridge`

## How it works

What the functions of this type call:

1. `call` calls `listed_folders`, then `connected`, then `failed` (all in [[Bridge Module]]), then `repo_arg` in [[Guard Module]], then `open_allowed` in [[Agent Projects Module]], then `data_dir` in [[Paths Module]], and 10 more.
2. `call_global` calls `listed_folders`, then `connected` (both in [[Bridge Module]]).
3. `screen` calls `data_dir` in [[Paths Module]], then `load` in [[Agents Off Module]], then `session_folders`, then `verdict` (both in [[Guard Module]]), then `file` in [[Agents Off Module]], then `repo_arg` in [[Guard Module]], and 6 more.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

Declared as `pub(crate) struct Bridge`.

Members:

- `call` — run blocking backend work for one tool call. Failures are returned to the agent as tool errors it can read and act on. With folders on the list, the repository the call reaches is checked once its id is known, and the call is refused when its folder is kept from coding agents or holds a kept folder. `screen` decided on a lookup of its own, or on none when the backend was not up yet, and `repo_id` falls back to a repository's name when it cannot add a path; so only the id the work is given is trusted. One listing serves the lookup of an id or name and that check.
- `call_global` — `Bridge::call` for a request that concerns no single repository. `work` gets the folders on the list, to leave out what they keep.
- `pub(crate) fn screen( &self, arguments: Option<&serde_json::Map<String, Value>>, ) -> Option<String>` — the refusal text when this call may not go ahead. The list is read on every call. The session folders and a path `repo` argument are checked without a backend; only an id or name `repo` argument connects, for one `GET /v1/repos`. When that fails the session folders alone decide here, and `Bridge::call` checks the repository the call reaches. A session folder that is kept, or holds a kept folder, refuses with the entry's path; a `repo` argument that is or reaches such a folder refuses with no path, for that repository alone.

## Depends on

- [[Guard Module]] — uses `direct_path`, `listed_project`, `lookup_name`, `path_of`
- [[Bridge Module]] — uses `connected`, `failed`, `listed_folders`, `open_off`
- [[Agents Off Module]] — uses `blocking`, `file`, `load`, `repo_refusal`
- [[Backend]] — uses `Backend`, `repo_id`
- [[Format Module]] — uses `field`
- [[Agent Projects Module]] — uses `open_allowed`
- [[Paths Module]] — uses `data_dir`
- [[ClaimIds]] — uses `ClaimIds`

## Used by

- [[codewiki-mcp]] — from `a_session_in_a_folder_that_holds_a_kept_one_is_refused`, `an_id_or_name_naming_a_kept_repo_is_refused_after_one_lookup`, `call_refuses_a_kept_repo_reached_by_the_name_fallback`, `call_refuses_a_kept_repo_that_screen_could_not_look_up`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[Bridge Module]]
