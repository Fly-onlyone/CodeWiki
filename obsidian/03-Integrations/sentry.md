---
tags: [integration]
---

# sentry

> External crate `sentry`, imported by 4 source files.

## What it does

Sentry is an error tracking service. The `sentry` crate sends it error reports, panics and request traces from the long-running programs: the app, the backend and the MCP bridge. All of it goes through the `cw-telemetry` crate, so the rest of the code does not set Sentry up by itself. Reports are off unless the environment or the user's choice turns them on.

## Used for

Imported by 4 source files. Main users:

- [[Api Module]] — imports `protocol::SpanStatus`
- [[Group Module]] — imports `protocol::Event`
- [[Scrub Module]] — imports `protocol::Breadcrumb`, `protocol::Context`, `protocol::DebugImage`, `protocol::Event` and 1 more
- [[cw-telemetry]] — imports `integrations::log::LogFilter`, `integrations::log::RecordMapping`, `integrations::log::SentryLogger`, `integrations::log::breadcrumb_from_record` and 1 more

## Configuration

- `crates/cw-telemetry/Cargo.toml` — declares the dependency: version `0.49.6`, locked `0.49.6`, features `backtrace`, `contexts`, `debug-images`, `log`, `panic`, `rustls`, `ureq`, without its default features

## Wire-up

Each program calls `init` first in `main`. It replaces the plain log setup. Log records still go to the log file. With reporting on, `init` puts Sentry's logger around the file logger.

- An Error record becomes a report. Info and Warn records go with the next report as its trail. Debug and Trace are dropped.
- A panic is reported by Sentry's own hook, with a backtrace. The log record of the panic is left out.
- Records from `sentry`, `ureq` and `rustls` are ignored, so the sender never reports on itself.
- The app's `page` records name the note that was drawn, so they are ignored too.
- Two Error cases are trail only: a graphics device loss that the UI recovers from, and a refused read of the pointer position while Windows shows another desktop. A hung or reset device stays a report.

`init` returns a `Guard`. Hold it until `main` returns, because its drop sends what is queued. `flush` sends the queue early, waiting up to two seconds.

The backend adds request traces. `trace_request` in the API module starts a transaction named by method and route, and `span_status` maps the HTTP status to a Sentry status. It runs only while `sending` is true. `trace_name` skips the polled routes `/v1/health` and `/v1/status`. `task_hub` gives each request its own hub. The trace rate is 0.1 unless `SENTRY_TRACES_SAMPLE_RATE` holds a number from 0 to 1.

Before sending, `scrub` runs on every event and breadcrumb. It drops the host name and user, and the query, headers, cookies and body of a request. It replaces every absolute Windows path in a message, exception or breadcrumb with a placeholder. Loaded programs and the log record's source file keep only their file name. Each event is tagged with its program. Then `group` sets its fingerprint.

## Auth mode

The only credential is the DSN, a project address. It comes from the `SENTRY_DSN` variable, or from the build, where the release workflow sets `CODEWIKI_SENTRY_DSN` at compile time. A DSN from the environment always reports. A built-in DSN reports only while the user's switch is on. The switch is the file `error_reports.txt` in the app folder under `%APPDATA%`, holding the word `on`. A workflow with no DSN to give sets the variable empty, and that counts as no DSN. This note holds no DSN value.

## Gotchas

- Turning the switch on takes effect at the next start. Turning it off holds within about five seconds: the file is read again at most every five seconds, and each event is checked before it is sent.
- `send_default_pii` is false, and the scrub rules run in `before_send`. A new field on an event that holds user text needs a scrub rule.
- The request log and the trace record method, path or route, status and time only. Never add the query, headers or body to either: they carry search text, notes and the bearer token.
- A 400 or 404 answer of the backend is a refused request, not an error: only a 500 is logged at Error and so becomes a report.
- In the app, a note the backend does not find is reported only when no cause is known: its file is not gone, and the app's list was not older than the last status. A stale list is no defect, so it stays out of Sentry.
- The scrub rules cover events and breadcrumbs. The log files follow their own rules.
- A DSN that does not parse means no reports, with no error.
- The environment name is `development` for a debug build and `production` for a release, unless `SENTRY_ENVIRONMENT` is set.
- Request traces are recorded only while reports are sending.
- `group::fingerprint` adds the shape of the message (digit runs become N) to the default grouping of an event that has a message and no exception. Without it, every failure logged at one call site shares one issue. A panic keeps the default.
- A path with spaces is followed past a space only in limited cases, so a folder name with spaces can still leave a tail.
- Debug builds keep the switch under a different folder name than release builds.

## See also

- [[_index]]
