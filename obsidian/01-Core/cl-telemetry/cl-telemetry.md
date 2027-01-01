---
tags: [core, cl-telemetry]
---

# cl-telemetry

> Error reports of CodeLore's programs to Sentry: opt-in, scrubbed of paths and request data.

## What it does

Sends error reports to Sentry from the long-running programs: the app, the backend and the MCP bridge. It is opt-in. A program reports only if `SENTRY_DSN` is set in its environment, or if the build carries a DSN and the user turned on Send error reports in Settings. Everything is scrubbed first, see [[Scrub Module]].

## Source

- `crates/cl-telemetry/Cargo.toml` — package manifest
- `crates/cl-telemetry/src/lib.rs` — crate root

## How it works

`init` replaces the plain log setup. `start` calls `choose`: the environment DSN always wins, and the built-in one is used only when the consent file says `on`. The build gets its DSN from `CODELORE_SENTRY_DSN`, or from the older `CODEWIKI_SENTRY_DSN` when the new one is missing or empty. A DSN that does not parse means no reports, not a crash. The mode is stored once in `MODE`. Sentry is set up with no personal data, a stack trace on every event, the release `codelore@<version>`, and the trace rate from the environment (default 0.1).

The log layer maps records. An Error record becomes a report. Info and Warn become the trail (breadcrumbs). Debug and Trace are dropped. Panics are left to Sentry's own hook. Records from the sending crates (`sentry`, `ureq`, `rustls`) are ignored, so reporting cannot report on itself. So is the `page` target, which names drawn notes. gpui's failed load of the font probe family is not even trail.

Three kinds of Error record are only trail, because the app is not broken: a recovered graphics device loss (code 0x887A0005 and the errors that follow), gpui failing to read the pointer's place on another desktop (code 0x80070005), and gpui finding no monitor while the screen is off. A hung device, and any other failure of that read, still give a report. The device records are recognised by a target that starts with `gpui_`, whichever gpui crate writes them. `map_record` makes these choices.

Every event passes `before_send`, which asks `allowed` again, then calls `scrub::event`, then sets the grouping fingerprint (see [[Group Module]]). Each breadcrumb passes `scrub::breadcrumb`. In switch mode `allowed` reads the consent file at most every five seconds. `set_consent` writes or removes the file. `sending` tells whether this process reports now, and the backend traces a request only then.

## Items

Modules:

- [[Group Module]] — how reports are grouped into issues.
- [[Scrub Module]] — what is taken out of a report before it leaves the machine.

Defined at the crate root:

- `pub const DSN_ENV: &str` — environment variable naming the project to report to. It needs no switch: whoever sets it chose to report.
- `pub const ENVIRONMENT_ENV: &str` — environment variable naming the environment of the reports. Without it, `development` for a debug build and `production` for a release build.
- `pub const TRACES_RATE_ENV: &str` — environment variable with the share of backend requests traced, from 0 to 1. `DEFAULT_TRACES_RATE` without it.
- `pub const DEFAULT_TRACES_RATE: f32` — the share of backend requests traced when `TRACES_RATE_ENV` is unset.
- `pub const CONSENT_FILE: &str` — the file in `%APPDATA%\CodeLore` that holds the user's choice: `on`, or absent.
- [[Reporting]] — whether and how this program can report.
- `pub fn reporting() -> Reporting` — how this program can report, for the Settings page.
- `fn built_in_dsn() -> Option<&'static str>` — private function, returns `Option<&'static str>`; called by `reporting`, `start`.
- `pub fn consent_path() -> Option<PathBuf>` — where the user's choice is kept: `%APPDATA%\CodeLore\error_reports.txt`, or under `CodeLore-Dev` in a development build (`cl_core::paths::APP_FOLDER`).
- `pub fn consent() -> bool` — whether the user turned on "Send error reports".
- `fn read_consent(path: &Path) -> bool` — private function, returns `bool`; called by `consent`.
- `pub fn set_consent(on: bool) -> io::Result<()>` — keep the user's choice. Off removes the file.
- `fn allowed() -> bool` — whether a report may leave now: always under `SENTRY_DSN`, and under the switch while it is still on.
- `fn switch_on() -> bool` — the switch, read again at most every `RECHECK`: a backend traces requests, and need not read a file for each.
- `pub fn sending() -> bool` — whether this process sends reports now: `init` started them and the user has not turned them off since. The backend traces a request only then.
- `pub struct Guard` — keeps the reports going; hold it until `main` returns, whose end sends what is still queued.
- `pub fn init(name: &'static str, default: LevelFilter) -> Guard` — start the logs of program `name` as `cl_core::logs::init` does, and its error reports when they are allowed (see the crate's documentation). Call first in `main`.
- `pub fn flush()` — send what is queued, waiting up to two seconds. For a program that is about to end by a path that skips the end of `main`.
- `pub fn send_test_report(name: &str)` — A report that a check can look for: an Error record, which becomes an event when reports are on.
- `pub fn task_hub() -> Arc<sentry::Hub>` — the hub a task of its own reports through, so that what one request adds to its scope stays out of the others.

And 15 more items.

## Depends on

- [[Logs Module]] — uses `flush`, `init_with`, `is_font_probe`
- [[Scrub Module]] — uses `breadcrumb`, `event`
- [[cl-core]] — uses `VERSION`
- [[Paths Module]] — uses `roaming_dir`
- [[Group Module]] — uses `fingerprint`
- [[Reporting]] — uses `Reporting`

## Used by

- [[codelore-app]] — from `main`, `open_main_window`, `run_action_with`, `settings_doc`
- [[codelore]] — from `main`, `sentry_test`
- [[codelore-mcp]] — from `main`
- [[Api Module]] — from `trace_request`
- [[Settings Pages Module]] — from `error_reports`

## Tested by

31 tests inline in the crate's source files.

```sh
cargo test -p cl-telemetry
```

## What the tests protect

All tests sit inside the crate's two source files and run without a network or a Sentry project.

They hold in place:

- Who may report: the environment DSN wins, the built-in DSN needs the switch (and is the new compile-time variable before the legacy one), the switch is a file that says `on`, and a process that never started reports sends nothing.
- The trace rate is a number from 0 to 1, or the default.
- Which log records become reports: Error is a report, Warn and Info are trail, Debug and Trace are dropped. Panic records, the records of the sending crates and the app's drawn-page line are left out, and the font probe's warning is dropped entirely.
- Three Error records that are not faults are only trail: a recovered graphics device loss, a pointer read refused on another desktop, and no monitor while the screen is off. A hung device, any other pointer error and any other error of the same gpui module stay reports.
- What [[Scrub Module]] removes before a report leaves: paths, host, user, request data and the build machine's file paths.

Unprotected: `init` and the real client setup, so a wrong release name or option would not be noticed. Nothing checks that `before_send` calls the scrubber, the five second recheck, the flush, or the per-request hub. Whether a report truly reaches Sentry is checked only by hand.

## Gotchas

- Turning reports on takes effect at the next start of each program. Turning them off holds within about five seconds, with no restart.
- `SENTRY_DSN` needs no switch. Whoever sets it chose to report, and the Settings switch does not stop it.
- The release workflow may set the built-in DSN empty. An empty or blank value counts as no DSN.
- Hold the `Guard` until `main` ends. A program that exits another way should call `flush` first, which waits up to two seconds.
- Development builds keep the consent file under a separate folder name, so they never share the choice of an installed copy.
- `consent_path` needs `APPDATA`. Without it there is no switch, and `set_consent` fails.
- Scrubbing handles Windows paths only, see [[Scrub Module]].

## See also

- [[_index]]
- [[Crate Dependency Flow]]
