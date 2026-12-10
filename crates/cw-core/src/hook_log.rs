//! A local log of what the tool-use hook told agents about their own project.
//!
//! `codewiki hook tool-use` adds one line to `hook-facts.log` in the data
//! directory for each card, one-line note and reminder of the search tools it
//! prints: the UTC date, the host, the kind, how many characters, how many
//! milliseconds the hook took, and whether the card holds a part from the
//! backend. No path, no note name and no text is written, and nothing is ever
//! sent anywhere. `codewiki hook stats` prints the totals.
//!
//! The file is moved aside to `hook-facts.log.old` (one generation) when it
//! grows over [`MAX_BYTES`]. A failure to write is the caller's to ignore: it
//! never changes what the hook says.
//!
//! A line is `2026-12-10 claude-code card 1534 87 yes`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// Name of the log file in the data directory.
pub const FILE: &str = "hook-facts.log";

/// The name the log is moved to when it is over [`MAX_BYTES`].
pub const OLD_FILE: &str = "hook-facts.log.old";

/// How large the log may grow before it is moved aside.
pub const MAX_BYTES: u64 = 1_000_000;

/// Path of the log.
pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE)
}

/// What the hook printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A full card of what the wiki says about a file.
    Card,
    /// One line about a file, for an agent that had its share of cards.
    Line,
    /// The reminder of the search tools.
    Reminder,
}

impl Kind {
    /// The word the log has for it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Card => "card",
            Self::Line => "line",
            Self::Reminder => "reminder",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Self::Card, Self::Line, Self::Reminder]
            .into_iter()
            .find(|kind| kind.as_str() == word)
    }
}

/// Whether a card holds the part the backend gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The part arrived within the budget.
    Yes,
    /// The backend was asked, and it did not answer in time, or at all.
    No,
    /// The backend was not asked: a worktree, or the text has no such part.
    Skipped,
}

impl Part {
    fn as_str(self) -> &'static str {
        match self {
            Self::Yes => "yes",
            Self::No => "no",
            Self::Skipped => "skipped",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        [Self::Yes, Self::No, Self::Skipped]
            .into_iter()
            .find(|part| part.as_str() == word)
    }
}

/// One thing the hook printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    /// The agent host: `claude-code` or `codex`.
    pub host: &'a str,
    pub kind: Kind,
    /// Characters of the text.
    pub chars: usize,
    /// Milliseconds from the start of the hook to its answer.
    pub millis: u64,
    pub part: Part,
}

/// The UTC date of `secs` seconds after the Unix epoch, as `2026-12-10`.
pub fn utc_date(secs: u64) -> String {
    // Days since 1970-01-01 to a civil date (proleptic Gregorian calendar).
    let days = (secs / 86_400) as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// The line of the log for `entry` on `date`.
pub fn line(entry: &Entry, date: &str) -> String {
    format!(
        "{date} {} {} {} {} {}",
        entry.host,
        entry.kind.as_str(),
        entry.chars,
        entry.millis,
        entry.part.as_str()
    )
}

/// Add a line for each of `entries`, dated now. Moves the log aside first when
/// it is over [`MAX_BYTES`]. Creates the data directory when it is missing.
pub fn record(data_dir: &Path, entries: &[Entry]) -> Result<()> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    record_on(data_dir, &utc_date(now), entries)
}

fn record_on(data_dir: &Path, date: &str, entries: &[Entry]) -> Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    std::fs::create_dir_all(data_dir).map_err(|e| Error::io(data_dir, e))?;
    let path = file(data_dir);
    if std::fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_BYTES) {
        // A rename replaces the old generation in one step. Two hooks may both
        // find the log too large: the second rename then fails, or moves the
        // first one's new log aside, and either way it writes on.
        let _ = std::fs::rename(&path, data_dir.join(OLD_FILE));
    }
    let mut text = String::new();
    for entry in entries {
        text.push_str(&line(entry, date));
        text.push('\n');
    }
    // One write for all the lines: a line is never split by another hook's.
    let mut log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| Error::io(&path, e))?;
    log.write_all(text.as_bytes())
        .map_err(|e| Error::io(&path, e))
}

/// What the log says about one host and kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Total {
    pub host: String,
    pub kind: Kind,
    pub count: usize,
    pub chars: usize,
    pub median_ms: u64,
    pub max_ms: u64,
    /// How many of the lines had the part from the backend.
    pub with_part: usize,
}

/// The totals of the lines in `text`, for each host and kind. A line that is
/// not a line of the log is left out.
pub fn totals(text: &str) -> Vec<Total> {
    #[derive(Default)]
    struct Sums {
        chars: usize,
        millis: Vec<u64>,
        with_part: usize,
    }
    let mut groups: BTreeMap<(String, Kind), Sums> = BTreeMap::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let (_date, host, kind, chars, millis, part) = (
            words.next(),
            words.next(),
            words.next().and_then(Kind::parse),
            words.next().and_then(|w| w.parse::<usize>().ok()),
            words.next().and_then(|w| w.parse::<u64>().ok()),
            words.next().and_then(Part::parse),
        );
        let (Some(host), Some(kind), Some(chars), Some(millis), Some(part), None) =
            (host, kind, chars, millis, part, words.next())
        else {
            continue;
        };
        let sums = groups.entry((host.to_string(), kind)).or_default();
        sums.chars += chars;
        sums.millis.push(millis);
        sums.with_part += usize::from(part == Part::Yes);
    }
    groups
        .into_iter()
        .map(|((host, kind), mut sums)| {
            sums.millis.sort_unstable();
            Total {
                host,
                kind,
                count: sums.millis.len(),
                chars: sums.chars,
                median_ms: sums.millis[sums.millis.len() / 2],
                max_ms: sums.millis.last().copied().unwrap_or(0),
                with_part: sums.with_part,
            }
        })
        .collect()
}

/// What `codewiki hook stats` prints for the log text `text`.
pub fn stats_text(text: &str) -> String {
    let totals = totals(text);
    if totals.is_empty() {
        return "nothing logged yet\n".to_string();
    }
    let mut out = format!(
        "{:<12} {:<9} {:>6} {:>11} {:>10} {:>7} {:>13}\n",
        "host", "kind", "count", "characters", "median ms", "max ms", "with backend"
    );
    for total in totals {
        out.push_str(&format!(
            "{:<12} {:<9} {:>6} {:>11} {:>10} {:>7} {:>12}%\n",
            total.host,
            total.kind.as_str(),
            total.count,
            total.chars,
            total.median_ms,
            total.max_ms,
            total.with_part * 100 / total.count
        ));
    }
    out
}

/// The log and the generation moved aside, oldest first, as text. A file that
/// is missing or cannot be read adds nothing.
pub fn read_all(data_dir: &Path) -> String {
    let read = |name: &str| std::fs::read_to_string(data_dir.join(name)).unwrap_or_default();
    read(OLD_FILE) + &read(FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(host: &str, kind: Kind, chars: usize, millis: u64, part: Part) -> Entry<'_> {
        Entry {
            host,
            kind,
            chars,
            millis,
            part,
        }
    }

    #[test]
    fn a_date_is_the_utc_day() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
        assert_eq!(utc_date(1_765_324_800), "2025-12-10");
        assert_eq!(utc_date(1_765_324_800 + 86_399), "2025-12-10");
        assert_eq!(utc_date(1_765_324_800 + 86_400), "2025-12-11");
        assert_eq!(utc_date(1_781_049_600), "2026-06-10");
    }

    #[test]
    fn a_line_holds_the_date_and_numbers_and_no_text() {
        let e = entry("claude-code", Kind::Card, 1534, 87, Part::Yes);
        assert_eq!(
            line(&e, "2026-12-10"),
            "2026-12-10 claude-code card 1534 87 yes"
        );
        let e = entry("codex", Kind::Reminder, 600, 3, Part::Skipped);
        assert_eq!(
            line(&e, "2026-12-10"),
            "2026-12-10 codex reminder 600 3 skipped"
        );
    }

    #[test]
    fn lines_are_added_and_the_log_is_moved_aside_when_over_one_megabyte() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("not-made-yet");
        let one = [entry("codex", Kind::Line, 90, 2, Part::Skipped)];
        record_on(&data, "2026-12-10", &one).unwrap();
        record_on(&data, "2026-12-11", &one).unwrap();
        let text = std::fs::read_to_string(file(&data)).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.starts_with("2026-12-10 codex line 90 2 skipped\n"));
        // Over the size: the next line starts a new file.
        std::fs::write(file(&data), vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        record_on(&data, "2026-12-12", &one).unwrap();
        assert_eq!(
            std::fs::read_to_string(file(&data)).unwrap(),
            "2026-12-12 codex line 90 2 skipped\n"
        );
        assert_eq!(
            std::fs::metadata(data.join(OLD_FILE)).unwrap().len(),
            MAX_BYTES + 1
        );
        // One generation only: the next move replaces it.
        std::fs::write(file(&data), vec![b'y'; MAX_BYTES as usize + 5]).unwrap();
        record_on(&data, "2026-12-13", &one).unwrap();
        assert_eq!(
            std::fs::metadata(data.join(OLD_FILE)).unwrap().len(),
            MAX_BYTES + 5
        );
        assert_eq!(std::fs::read_dir(&data).unwrap().count(), 2);
    }

    #[test]
    fn a_move_aside_that_fails_still_writes_the_line() {
        // As when another hook moved the log at the same moment: the move
        // fails, nothing is deleted, and the line is written all the same.
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path();
        std::fs::create_dir(data.join(OLD_FILE)).unwrap();
        std::fs::write(data.join(OLD_FILE).join("kept"), "x").unwrap();
        std::fs::write(file(data), vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        let one = [entry("codex", Kind::Line, 90, 2, Part::Skipped)];
        record_on(data, "2026-12-12", &one).unwrap();
        let text = std::fs::read_to_string(file(data)).unwrap();
        assert!(text.ends_with("2026-12-12 codex line 90 2 skipped\n"));
        assert!(data.join(OLD_FILE).join("kept").exists());
    }

    #[test]
    fn a_log_that_cannot_be_written_is_an_error_the_caller_may_ignore() {
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("data");
        std::fs::write(&blocked, "a file").unwrap();
        let one = [entry("codex", Kind::Line, 90, 2, Part::Skipped)];
        assert!(record_on(&blocked, "2026-12-10", &one).is_err());
        // Nothing to write is nothing that can fail.
        assert!(record_on(&blocked, "2026-12-10", &[]).is_ok());
    }

    #[test]
    fn totals_are_kept_for_each_host_and_kind() {
        let text = "\
2026-12-10 claude-code card 1000 10 yes
2026-12-10 claude-code card 2000 30 no
2026-12-10 claude-code card 1500 20 yes
2026-12-10 claude-code card 500 100 skipped
2026-12-10 codex line 80 1 skipped
not a line
2026-12-10 codex card 10 x yes
2026-12-10 codex card 10 5 yes extra
2026-12-11 claude-code reminder 600 2 skipped
";
        let totals = totals(text);
        assert_eq!(totals.len(), 3);
        let card = &totals[0];
        assert_eq!((card.host.as_str(), card.kind), ("claude-code", Kind::Card));
        assert_eq!(card.count, 4);
        assert_eq!(card.chars, 5000);
        // The upper median of 10, 20, 30, 100.
        assert_eq!((card.median_ms, card.max_ms), (30, 100));
        assert_eq!(card.with_part, 2);
        assert_eq!(totals[1].kind, Kind::Reminder);
        assert_eq!(
            (totals[2].host.as_str(), totals[2].kind),
            ("codex", Kind::Line)
        );
        let printed = stats_text(text);
        assert!(
            printed.contains("claude-code") && printed.contains("50%"),
            "{printed}"
        );
        assert_eq!(stats_text(""), "nothing logged yet\n");
    }
}
