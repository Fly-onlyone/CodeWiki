---
tags: [core, cw-core, module]
---

# Hook Log Module

> A local log of what the tool-use hook told agents about their own project.

## What it does

This module is a small local log that lets the owner see what the tool-use hook costs. For each card, one-line note and search reminder the hook prints, it adds one line to `hook-facts.log` in the data folder: the UTC date, the host, the kind, the number of characters, the milliseconds the hook took, and whether the card had a part from the backend. No path, note name or text is written, and nothing is sent anywhere. `codewiki hook stats` reads the log back and prints totals.

## Source

- `crates/cw-core/src/hook_log.rs` — module `cw_core::hook_log`

## How it works

`record` takes the entries of one hook answer, dates them with today's UTC date (`utc_date` turns seconds since the Unix epoch into a calendar date) and calls `record_on`. That does nothing for an empty list. It creates the data folder, and when the log is over `MAX_BYTES` (one million bytes) it renames it to `hook-facts.log.old`, replacing the older generation. Then all the lines are written in one append, so lines of two hooks never mix.

`read_all` returns the old file and the current one as one text, oldest first; a missing file adds nothing. `totals` groups the lines by host and kind and gives count, characters, median and maximum milliseconds, and how many lines had the backend part. Lines that do not match the format, such as a wrong word, a bad number or an extra field, are skipped. `stats_text` formats these as a table with the percentage of cards that had the backend part, or `nothing logged yet`.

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

## What the tests protect

The tests check the date arithmetic against known dates, including a leap day and the day boundary. They check the exact line format, which holds only numbers and words. They check that lines append, that the log moves aside once over the limit, that only one old generation is kept, and that a failed move aside still writes the line. A log that cannot be written is an error the caller may ignore, while writing nothing never fails. The totals test checks grouping, the upper median, the maximum, the backend count, and that malformed lines are left out.

They do not test two hooks writing at the same moment, or how the hook uses the log.

## Gotchas

- A write failure is returned as an error, but the caller (the hook) must ignore it: the log must never change what the hook says.
- The median is the upper median for an even count.
- The log keeps one old generation only, so at most about two megabytes of history remain.
- A line with extra words is dropped by `totals`, so adding a field to the format needs a change in the parser too.

## See also

- [[_index]]
- [[cw-core]]
