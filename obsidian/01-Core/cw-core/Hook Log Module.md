---
tags: [core, cw-core, module]
---

# Hook Log Module

> A local log of what the tool-use hook told agents about their own project.

## What it does

`codewiki hook tool-use` adds one line to `hook-facts.log` in the data directory for each card, one-line note and reminder of the search tools it prints: the UTC date, the host, the kind, how many characters, how many milliseconds the hook took, and whether the card holds a part from the backend. No path, no note name and no text is written, and nothing is ever sent anywhere. `codewiki hook stats` prints the totals.

The file is moved aside to `hook-facts.log.old` (one generation) when it grows over `MAX_BYTES`. A failure to write is the caller's to ignore: it never changes what the hook says.

A line is `2026-12-10 claude-code card 1534 87 yes`.

## Source

- `crates/cw-core/src/hook_log.rs` — module `cw_core::hook_log`

## How it works

1. `own_project_hook` in [[Tool Use Module]] calls `record`. `record` calls `record_on`, then `utc_date`. `record_on` calls `Error::io` in [[Error]], then `file`, then `line`.
2. `stats_hook` in [[Hook Module]] calls `stats_text`. `stats_text` calls `totals`.
3. `stats_hook` in [[Hook Module]] calls `read_all`.

Calls are listed in the order of the source; a condition or a loop around a call is not shown.

## Items

- `pub const FILE: &str` — name of the log file in the data directory.
- `pub const OLD_FILE: &str` — the name the log is moved to when it is over `MAX_BYTES`.
- `pub const MAX_BYTES: u64` — how large the log may grow before it is moved aside.
- `pub fn file(data_dir: &Path) -> PathBuf` — path of the log.
- `pub enum Kind` — what the hook printed.
- `pub enum Part` — whether a card holds the part the backend gave.
- `pub struct Entry<'a>` — one thing the hook printed.
- `pub fn utc_date(secs: u64) -> String` — the UTC date of `secs` seconds after the Unix epoch, as `2026-12-10`.
- `pub fn line(entry: &Entry, date: &str) -> String` — the line of the log for `entry` on `date`.
- `pub fn record(data_dir: &Path, entries: &[Entry]) -> Result<()>` — add a line for each of `entries`, dated now. Moves the log aside first when it is over `MAX_BYTES`. Creates the data directory when it is missing.
- `fn record_on(data_dir: &Path, date: &str, entries: &[Entry]) -> Result<()>` — private function, returns `Result<()>`; called by `record`.
- `pub struct Total` — what the log says about one host and kind.
- `pub fn totals(text: &str) -> Vec<Total>` — the totals of the lines in `text`, for each host and kind. A line that is not a line of the log is left out.
- `pub fn stats_text(text: &str) -> String` — what `codewiki hook stats` prints for the log text `text`.
- `pub fn read_all(data_dir: &Path) -> String` — the log and the generation moved aside, oldest first, as text. A file that is missing or cannot be read adds nothing.

## Depends on

- [[Error Module]] — uses `Result`
- [[Error]] — uses `io`

## Used by

- [[Tool Use Module]] — from `Facts`, `own_project_hook`
- [[Hook Module]] — from `stats_hook`

## Tested by

6 tests inline in `crates/cw-core/src/hook_log.rs`.

```sh
cargo test -p cw-core --lib hook_log::
```

## See also

- [[_index]]
- [[cw-core]]
