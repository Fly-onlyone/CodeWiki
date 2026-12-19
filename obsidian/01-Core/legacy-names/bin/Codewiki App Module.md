---
tags: [core, legacy-names, module]
---

# Codewiki App Module

> `codewiki-app`, the desktop app under its old name, which CodeWiki 0.10's updater starts after an update: starts `codelore-app` beside it and ends.

## What it does

This is the desktop app under its old name. An installed CodeWiki 0.10 updates itself with an updater that knows only the old names. After the update it starts `codewiki-app.exe`. This program makes that start work: it starts `codelore-app` from the same folder and ends. It is built as a Windows program, not a console one, so it opens no terminal window.

## Source

- `crates/legacy-names/src/bin/codewiki-app.rs` — module `legacy_names::bin::codewiki_app`

## How it works

`main` gives the program's own arguments to `legacy_names::start` with the target name `codelore-app` and exits with its status. `start` looks for the target beside this executable. If it is missing, one line goes to standard error and the status is 1. Otherwise it starts the app with standard input, output and error closed, at normal priority, with the old-name mark removed from the environment, and returns 0 as soon as the app has started, without waiting for it.

## Items

- `fn main()` — private function.

## Depends on

- [[legacy-names]] — uses `args`, `start`

## Tested by

No test reaches this code.

## Gotchas

- Unlike the two console shims, it does not wait for its target and passes no exit status back. The app is long-lived and starts the backend and other programs.
- It removes `CODELORE_LEGACY`, so the app and what it starts do not count as asked for by an old plugin.
- Its error line is lost, since the Windows subsystem has no console; a missing app shows only as status 1.
- Only its missing-program status is tested; no test starts a real app through it.

## See also

- [[_index]]
- [[legacy-names]]
