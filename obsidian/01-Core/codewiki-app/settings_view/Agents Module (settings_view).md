---
tags: [core, codewiki-app, module]
---

# Agents Module (settings_view)

> The agents' part of the settings: their switches, who decides proposals, and the folders kept from them.

## Source

- `crates/codewiki-app/src/settings_view/agents.rs` — module `codewiki_app::settings_view::agents`

## How it works

1. `AppView::refresh_agents_off` in [[codewiki-app]] and `State::new` in [[Settings View Module]] call `read_agents_off`. `read_agents_off` calls `data_dir` in [[Paths Module]], then `load`, then `unreadable`, then `file` (all in [[Agents Off Module]]).

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub(super) fn read_agents_off() -> Result<Vec<KeptFolder>, String>` — the list of folders kept from coding agents, or the text that says it cannot be read. The app reads it itself: the backend is not involved.

## Depends on

- [[Agents Off Module]] — uses `file`, `load`, `unreadable`
- [[Settings Pages Module]] — uses `KeptFolder`
- [[Paths Module]] — uses `data_dir`

## Used by

- [[codewiki-app]] — from `refresh_agents_off`
- [[Settings View Module]] — from `new`

## Tested by

No test file reaches this code within three steps.

## See also

- [[_index]]
- [[codewiki-app]]
