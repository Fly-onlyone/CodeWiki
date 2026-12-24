---
tags: [core, cl-telemetry, module]
---

# Group Module

> How reports are grouped into issues.

## What it does

This module decides how error reports are grouped into issues in the error tracker. Logged failures all carry the stack of the logging call site, so the tracker would put every failure from one place into one issue, and resolving it would hide new, different failures. Here the message text adds to the grouping key, so each kind of failure gets its own issue.

## Source

- `crates/cl-telemetry/src/group.rs` — module `cl_telemetry::group`

## How it works

`fingerprint` runs on each outgoing event after scrubbing. An event with an exception, such as a panic, is left alone. For any other event it takes the message, or the log entry message when there is none, and sets the fingerprint to the default plus the `shape` of the message. `shape` replaces every run of ASCII digits with a single N, so messages that differ only in numbers such as line or column fall into one issue. An event with no message keeps the default.

## Items

- `pub fn fingerprint(event: &mut Event<'static>)` — sets the fingerprint of `event` so that each kind of logged failure is an issue of its own. The log integration makes an event from an Error record with no exception, and every such event carries the stack of the thread that logged it. All failures logged at one call site then share one stack, Sentry groups by stack and ignores the message, and resolving that one issue hides every new failure. So an event with a message adds the `shape` of the message to the default fingerprint. An event with an exception (a panic) keeps the default. Call this after `crate::scrub::event`, so that only scrubbed text is used.
- `pub fn shape(message: &str) -> String` — `message` with every run of ASCII digits replaced by `N`.

## Used by

- [[cl-telemetry]] — from `start`

## Tested by

6 tests inline in `crates/cl-telemetry/src/group.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p cl-telemetry --lib group::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The inline tests check that messages differing only in digits group together, that different failures group apart and keep the default first, that an exception or an empty message keeps the default, that the log entry stands in for a missing message, and that `shape` changes digit runs only.

The tests in `crates/codelore-app/src/settings_pages/tests/mod.rs` also reach this module's crate. They check the error report switch on the settings page: it is off until the user turns it on, and a build without error reporting or an environment variable takes the choice away. They assert nothing about grouping.

No test checks that scrubbing happens before `fingerprint`; the module relies on its caller for that.

## Gotchas

- Call `fingerprint` after the scrubber, so only scrubbed text becomes part of a key.
- Only digits are normalised. Ids, paths or hashes in a message still split issues.
- A letter between digits, as in a2b, splits the run: the result is aNb.

## See also

- [[_index]]
- [[cl-telemetry]]
