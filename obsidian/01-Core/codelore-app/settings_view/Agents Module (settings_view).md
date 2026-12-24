---
tags: [core, codelore-app, module]
---

# Agents Module (settings_view)

> The agents' part of the settings: their switches, who decides proposals, and the folders kept from them.

## What it does

This module holds the app's handling of the agents' settings: the switches for auto explaining, who decides wiki proposals, whether agents may open or close projects, and whether they get a file's wiki facts before an edit. It also manages the list of folders kept from coding agents. Each change is saved to a file in the data folder, and the settings state is updated to match.

## Source

- `crates/codelore-app/src/settings_view/agents.rs` — module `codelore_app::settings_view::agents`

## How it works

`run_agent_settings_action` matches an action. For a switch it calls the matching `save` function from the settings files. On success it logs the change and updates `self.settings`. On failure it logs a warning and sets a short error text for the settings page. It returns false for any other action, so the caller can try other handlers.

The proposal review is two steps. `review_step` says whether to arm a risky choice or to save it. Saving also disarms the confirmation.

The list of kept folders is a file the app reads itself, so no backend is needed. `read_agents_off` loads it, marks each folder as missing when it is gone from disk, and turns a read error into a message for the page. `refresh_agents_off` runs it and works out, for every project of Home, whether agents are kept out, so no file is touched while a page is drawn. `keep_agents_out` and `let_agents_in` add or remove a folder. They tell the user when an existing entry already covers the folder. `pick_agents_folder` opens a folder dialog and sends the result back as a `KeepAgentsOut` action. The `reload_*` functions re-read files that another program, such as the backend, may change.

## Items

- `pub(super) fn read_agents_off() -> Result<Vec<KeptFolder>, String>` — the list of folders kept from coding agents, or the text that says it cannot be read. The app reads it itself: the backend is not involved.

## Depends on

- [[Agents Off Module]] — uses `file`, `load`, `unreadable`
- [[Paths Module]] — uses `data_dir`
- [[Settings Pages Module]] — uses `KeptFolder`

## Used by

- [[codelore-app]] — from `refresh_agents_off`
- [[Settings View Module]] — from `new`

## Tested by

- `crates/codelore-app/src/app/tests.rs`

```sh
cargo test -p codelore-app app::tests::
```

## What the tests protect

The app's test file reaches this module in the dependency graph, but none of its checks is about the agents' settings.

The settings page tests check the cards a user sees and the `review_step` rule that only a confirmation saves Approve everything. They do not run the code of this module. So these could break without any of those checks noticing: saving a switch and updating the state only on success, the error text after a failed save, disarming the review choice, reading the list of kept folders and marking missing ones, working out which projects are kept, the notes shown when a parent entry already covers a folder, and the folder dialog.

## Gotchas

- An unreadable list counts as empty when kept projects are worked out, and Settings shows the error.
- A failed change to the list reads the list again, so the page shows what is on disk.
- Removing a folder that is only covered by a parent entry does nothing but explain; the parent must be removed instead.
- Each switch saves to disk first and changes the state only on success.
- The folder dialog for keeping agents out needs no backend: the list is a file the app reads itself.

## See also

- [[_index]]
- [[codelore-app]]
