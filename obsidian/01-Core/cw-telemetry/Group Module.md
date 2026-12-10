---
tags: [core, cw-telemetry, module]
---

# Group Module

> How reports are grouped into issues.

## Source

- `crates/cw-telemetry/src/group.rs` — module `cw_telemetry::group`

## How it works

1. `start` in [[cw-telemetry]] calls `fingerprint`. `fingerprint` calls `shape`.

## Items

- `pub fn fingerprint(event: &mut Event<'static>)` — sets the fingerprint of `event` so that each kind of logged failure is an issue of its own. The log integration makes an event from an Error record with no exception, and every such event carries the stack of the thread that logged it. All failures logged at one call site then share one stack, Sentry groups by stack and ignores the message, and resolving that one issue hides every new failure. So an event with a message adds the `shape` of the message to the default fingerprint. An event with an exception (a panic) keeps the default. Call this after `crate::scrub::event`, so that only scrubbed text is used.
- `pub fn shape(message: &str) -> String` — `message` with every run of ASCII digits replaced by `N`.

## Used by

- [[cw-telemetry]] — from `start`

## Tested by

6 tests inline in `crates/cw-telemetry/src/group.rs`.

```sh
cargo test -p cw-telemetry --lib group::
```

## See also

- [[_index]]
- [[cw-telemetry]]
