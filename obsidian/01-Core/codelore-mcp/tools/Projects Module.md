---
tags: [core, codelore-mcp, module]
---

# Projects Module

> The tools about the project list and the repositories at large.

## What it does

This module holds the MCP tools about CodeLore's list of projects and about all repositories together: `list_repos`, `open_project`, `close_project`, `get_workspace` and `get_contracts`. It respects the owner's settings: folders kept from coding agents are hidden or refused, and opening or closing a project works only when the owner allowed it.

## Source

- `crates/codelore-mcp/src/tools/projects.rs` — module `codelore_mcp::tools::projects`

## How it works

`list_repos` and `get_workspace` run through `call_global`, which hands them the list of kept folders. `get_visible` fetches the backend's view and, when there are kept folders, drops the repositories they cover. `list_repos` uses `visible_repos` for the same effect. `get_contracts` has two modes: one repository, or `workspace: true` which matches calls and routes across all visible repositories.

`open_project` first refuses a path that is not an existing folder (when the owner allows opening), then asks the backend for the entry and the number of notes. The backend adds the folder to the list, unless the owner's setting forbids it. In that case the bridge has refused already. In a session whose own folder is kept from agents it is the one tool that answers, for another folder (see [[Bridge]]); its text then says that the other tools stay off and names none to call next.

`close_project` first checks the owner's switch. It then requires `repo`. `close_listed` looks the project up as a path or an id or a name, without ever registering a path. It refuses a kept folder, and refuses a name that more than one project has, listing their ids and paths. When the project is not in the list, it reports that. Otherwise it deletes the entry from the list through the backend.

## Items

- `close_listed` — remove the project `repo` names from the list, or find that it is not there. A path is looked up in the list and never registered, which is what every other tool does with one. Folders `entries` keep from coding agents are refused, by the folder written and by the one the list holds.
- `get_visible` — fetch `uri` and drop the repositories `entries` keep from it with `hide`. With an empty list the answer is returned as it is.

## Depends on

- [[Guard Module]] — uses `find_by_path`, `find_repo`, `named`, `repo_arg`
- [[Agents Off Module]] — uses `blocking`, `repo_refusal`
- [[Bridge Module]] — uses `text`, `visible_repos`
- [[Backend]] — uses `Backend`, `delete`
- [[Format Module]] — uses `field`

## Used by

- [[codelore-mcp]] — from `close_project`, `get_contracts`, `get_workspace`

## Tested by

- `crates/codelore-mcp/src/tests/screen.rs`

```sh
cargo test -p codelore-mcp tests::screen::
```

## What the tests protect

The tests run the tools against a stand-in backend and promise the owner's limits. Opening a kept folder is refused and its wiki is not read. A path that is no folder is not added. With opening turned off, no tool adds a folder, while listed projects still answer by path, id or name.

Closing is refused until the owner turns it on, needs `repo`, never registers a path in order to remove it, and refuses a kept folder. A name that two projects share removes nothing, while an id still works. The list of repositories, the workspace view and the workspace contracts leave out kept repositories and the folders that hold them, and they refuse when the kept list cannot be read.

Unprotected: the contracts of a single repository, the hotspot and error lines of the workspace view, its answer when no repository is registered, and the shared packages when some should be shown.

## Gotchas

- `close_project` has no default for `repo`. The folder an agent runs in would be added again by its next call, so closing it would do nothing.
- `open_project` in a kept session needs a `repo`. `close_project` stays refused there.
- Nothing on disk is deleted by closing: the folder, the wiki and the index stay.
- A refusal for a kept folder comes back as the tool's normal text, not as an error.
- A project open in the app stays on screen until the app reloads its list.
- `get_contracts` is lexical, so a route path built at run time is not seen.

## See also

- [[_index]]
- [[codelore-mcp]]
