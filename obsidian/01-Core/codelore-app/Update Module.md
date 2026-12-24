---
tags: [core, codelore-app, module]
---

# Update Module

> Updating the app: when to look for a new release, and what the settings page says about it.

## What it does

This module decides when the CodeLore app looks for a new release, and what the Version row of the settings page says about it. The download and install work is in [[cl-update]]. Here the app only keeps the state of the update, the user's on/off choice for the daily check, and the time of the last answer from GitHub.

An installed app checks once a day unless the user turned it off. It checks at start, and because the app stays in the tray for weeks, it also asks every hour whether the day is over.

## Source

- `crates/codelore-app/src/update.rs` — module `codelore_app::update`

## How it works

`State` is the one enum the settings page reads: not installed (a development build), idle, checking, up to date, a release available, unavailable with a reason, installing, or installed and waiting for a restart. `State::describe` turns each into the text of the Version row. `State::can_check` says whether a new check may start, and `State::installing` tells the app to start no new work while the backend is stopped.

`due` reads the stored time of the last answer through [[Prefs Module]] and passes it to `due_after`. `due_after` is true when no check ever ran, when a full day has passed, or when the stored time lies in the future.

`check` is blocking. It asks GitHub through `cl_update::check` with the current version. If the answer is anything but `Unavailable`, it stores the time. `State::from_check` turns the answer into a `State`.

`auto_check` and `set_auto_check` read and write the on/off setting. Only the value "off" turns the check off; a missing value means on.

## Items

- `const AUTO_CHECK: &str` — the setting that turns the daily check off ("off") or on.
- `const CHECKED: &str` — the setting that holds when GitHub last answered a check, in seconds since 1970.
- `pub enum State` — where the app stands with updates.
- `pub fn auto_check() -> bool` — whether the app checks by itself when it starts.
- `pub fn set_auto_check(on: bool)` — public function; called by `AppView::run_action_with`.
- `fn now() -> u64` — private function, returns `u64`; called by `check`, `due`, `due_after`.
- `pub fn due() -> bool` — whether the daily check is due.
- `fn due_after(last: Option<u64>, now: u64) -> bool` — due when it never ran, when a day has passed, or when the stored time is in the future (the clock was set back).
- `pub fn check() -> Check` — ask GitHub, and remember when it answered. Blocking.

And 1 more private item with no comment.

## Depends on

- [[Release Module]] — uses `Check`, `check`
- [[Prefs Module]] — uses `read`, `write`
- [[cl-core]] — uses `VERSION`
- [[cl-update]] — uses `api_base`
- [[Release]] — uses `Release`

## Used by

- [[codelore-app]] — from `AppView`, `check_for_update`, `install_update`, `open_main_window`
- [[Settings Pages Module]] — from `Model`, `updates`

## Tested by

3 tests inline in `crates/codelore-app/src/update.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p codelore-app update::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The tests inside `crates/codelore-app/src/update.rs` check three pure rules, with no network and no settings file:

- `due_after` is true when no check ever ran, when a full day has passed, and when the stored time lies in the future (the clock was set back). It is false one second short of a day.
- `State::describe` gives the Version row text for each state they try: the plain version when idle, a latest-version line when up to date, the new version when one is available, the reason when the check failed, and a development-build line when not installed.
- `State::can_check` refuses a new check while one runs, while an update installs, after one installed, and when not installed. It allows one when idle or when a release is waiting.

`crates/codelore-app/src/settings_pages/tests/mod.rs` holds what the Updates settings page offers for a state. Up to date, it offers a check. With a release available, it offers the install and no check. While a check runs, it offers neither. A development build offers no check and no daily switch. The daily check switch shows on or off and offers the opposite.

Unprotected: `check` and `due`, which need GitHub and the settings folder. No test proves that the time is saved only when GitHub answered, that an unreadable stored time counts as never checked, or that `auto_check` treats only the value off as off. The hourly look and the start-up check live in the app, outside this file.

## Gotchas

- The time is saved only when GitHub answered. A check with no network leaves the old time, so the next hourly look tries again.
- A stored time in the future (the clock was set back) counts as due. Otherwise the check would wait until the clock caught up.
- `check` blocks. Call it off the UI thread.
- The setting names `update_check` and `update_checked` are stored in prefs; renaming them resets every user's choice.

## See also

- [[_index]]
- [[codelore-app]]
