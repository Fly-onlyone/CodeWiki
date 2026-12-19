---
tags: [core, cw-telemetry]
---

# Reporting

> Whether and how this program can report.

## What it does

Says whether this program can send error reports to Sentry, and what controls it. The Settings page reads it to decide what to show under Diagnostics: a switch, a note that the environment decides, or nothing.

## Source

- `crates/cw-telemetry/src/lib.rs` — definition of `Reporting`

## How it works

`reporting` returns one of three values.

- `Environment`: the `SENTRY_DSN` variable is set and not blank. Reports go out, whatever the user's switch says. Whoever set the variable chose to report.
- `Switch`: the build carries a DSN and there is no `SENTRY_DSN`. The build gets its DSN at compile time from `CODELORE_SENTRY_DSN`, set by the release workflow, or from the older `CODEWIKI_SENTRY_DSN` when the new one is missing or empty (`pick_dsn`). The user's switch decides.
- `Unavailable`: neither exists. This build never reports.

The switch is the file `error_reports.txt` in the app folder under `%APPDATA%`. The text `on` means yes. No file, or any other text, means no. `choose` applies the rule at start: the environment DSN always wins, and the built-in DSN is used only when the file says `on`.

`init` stores the chosen mode in `MODE`. Later, `allowed` checks it before every report leaves. `Environment` always allows. `Switch` reads the file again, but at most every five seconds.

## Items

Declared as `pub enum Reporting`.

## Used by

- [[cw-telemetry]] — from `MODE`, `choose`, `reporting`
- [[Settings Pages Module]] — from `Fixture`, `Model`

## Tested by

13 tests inline in `crates/cw-telemetry/src/lib.rs`.

- [[Tests of cw-server (api.rs)]] — `crates/cw-server/tests/api/repos.rs`
- [[Tests of cw-server]] — `crates/cw-server/tests/embed_job.rs`

```sh
cargo test -p cw-telemetry --lib
cargo test -p cw-server --test api
cargo test -p cw-server --test embed_job
```

## What the tests protect

Inline tests in the crate hold the rule of who may report. The environment DSN always wins. The built-in DSN is used only while the user's switch is on. With neither, nothing is chosen. The built-in DSN is the new compile-time variable, then the old one, and an empty new one does not hide the old. The switch is a file that says `on`: a missing file or other text means off, surrounding spaces and a line break are fine, turning it off removes the file, and turning off what is already off is no error. A process that never started reports sends nothing. The log filter is also tested, though it is another part of the crate.

The server test files (`crates/cw-server/tests/api/repos.rs` and `crates/cw-server/tests/embed_job.rs`) are linked here only because the backend depends on this crate. No check in them names reporting.

Unprotected: `reporting` itself, because it reads the real environment and the compile-time DSN. The five second re-read of the switch, the effect of turning it on only at the next start, and the real send path to Sentry are not tested.

## Gotchas

- Turning the switch on takes effect at the next start of each program, because the client is only built in `init`.
- Turning it off holds at once, since each report is checked again before it is sent. The check may be up to five seconds behind.
- An empty or blank `SENTRY_DSN` counts as unset, and so does a blank built-in DSN. A DSN that does not parse means no reports, not a crash.
- The mode is only set when reporting starts. Before `init`, or in `Unavailable`, `allowed` is false.
- The Settings switch cannot stop reports when `SENTRY_DSN` is set.

## See also

- [[_index]]
- [[cw-telemetry]]
