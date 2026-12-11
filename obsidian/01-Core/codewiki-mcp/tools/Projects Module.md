---
tags: [core, codewiki-mcp, module]
---

# Projects Module

> The tools about the project list and the repositories at large.

## Source

- `crates/codewiki-mcp/src/tools/projects.rs` — module `codewiki_mcp::tools::projects`

## How it works

1. `Bridge::close_project` in [[codewiki-mcp]] calls `close_listed`. `close_listed` calls `repo_refusal` in [[Agents Off Module]], then `repo_arg` in [[Guard Module]], then `blocking` in [[Agents Off Module]], then `named` in [[Guard Module]], then `field` in [[Format Module]], then `find_repo` in [[Guard Module]], and 1 more.
2. `Bridge::get_contracts` and `Bridge::get_workspace` in [[codewiki-mcp]] call `get_visible`. `get_visible` calls `visible_repos` in [[Bridge Module]].

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `close_listed` — remove the project `repo` names from the list, or find that it is not there. A path is looked up in the list and never registered, which is what every other tool does with one. Folders `entries` keep from coding agents are refused, by the folder written and by the one the list holds.
- `get_visible` — fetch `uri` and drop the repositories `entries` keep from it with `hide`. With an empty list the answer is returned as it is.

## Depends on

- [[Guard Module]] — uses `find_by_path`, `find_repo`, `named`, `repo_arg`
- [[Bridge Module]] — uses `text`, `visible_repos`
- [[Agents Off Module]] — uses `blocking`, `repo_refusal`
- [[Backend]] — uses `Backend`, `delete`
- [[Format Module]] — uses `field`

## Used by

- [[codewiki-mcp]] — from `close_project`, `get_contracts`, `get_workspace`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-mcp]]
