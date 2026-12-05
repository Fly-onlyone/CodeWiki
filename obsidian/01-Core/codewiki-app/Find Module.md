---
tags: [core, codewiki-app, module]
---

# Find Module

> Finding text: where a query occurs in a string, ignoring case.

## What it does

Case-insensitive text search for the app. The sidebar filter uses it to match note names and folders. Find in note (Ctrl+F) uses it to list every match in the open note, step through them, and show a counter such as 3/12.

The hard part is that lower-casing can change a string's length. The query is searched in a lower-cased copy, and each hit is mapped back to byte ranges of the original text, so callers can slice or highlight the text they own. `Finder` also keeps the user's place when the note's text is rebuilt, and when a long note has not been parsed yet.

## Source

- `crates/codewiki-app/src/find.rs` — module `codewiki_app::find`

## How it works

`matches` lower-cases the query, then `fold` lower-cases the text one character at a time. `fold` also records, for each byte of the result, which original character it came from and whether it is the first byte of that character's lower-case form.

`matches` then runs a plain substring search on the folded text. For each hit it takes the start from the origin table. If the hit stops where a new original character begins, that is the end; if it stops inside one character's lower-case form, the whole character is taken. Hits never overlap. An empty query finds nothing.

`first` is the first hit of `matches`. `word_start` is for folder paths. It keeps only a hit at the start of the path or right after one of `WORD_BREAKS`, so "al" does not match `AppData\Local` in the middle of a word. A query with a slash or backslash is a piece of the path and may match anywhere.

`Finder` holds the match list and a current index, and has three ways to search:

- `search`: a new note or query. It starts at the first match.
- `search_again`: the same note's text built again (a reload, a drawn diagram). It keeps the match number, or takes the last one if there are fewer. It returns true when there was no match before and there is one now, so the app scrolls to it.
- `wait`: another note whose text is not parsed yet. It forgets all matches.

`next` and `previous` wrap around. `clear` resets everything when the bar closes. `label` gives the counter text.

## Items

- `pub const WORD_BREAKS: [char; 6]` — where a word of a folder path starts: after one of these.
- `struct Folded` — `text` lower-cased one character at a time, with, for each byte of the result, the character of `text` it came from.
- `fn fold(text: &str) -> Folded` — private function, returns `Folded`; called by `matches`.
- `pub fn matches(text: &str, query: &str) -> Vec<Range<usize>>` — every place `query` occurs in `text`, ignoring case, first to last and not overlapping, as byte ranges of `text`. An empty query occurs nowhere.
- `pub fn first(text: &str, query: &str) -> Option<Range<usize>>` — the first place `query` occurs in `text`, ignoring case.
- `pub fn word_start(path: &str, query: &str) -> Option<Range<usize>>` — the first place `query` occurs in the folder path `path`, ignoring case, where a folder name, or a word in one, starts with it: the folders every path goes through, such as `AppData\Local`, would otherwise match a query as short as "al". A query that holds a separator, such as `src\api`, names a piece of the path and matches anywhere in it.
- `pub struct Finder` — where find in note stands: the matches of its query in the text it last searched, and the one it is at.

## Used by

- [[codewiki-app]] — from `AppView`, `find_bar`, `find_step`, `mark_finds`
- [[Live Module]] — from `path_matches`
- [[Sidebar Tree Module]] — from `layout`

## Gotchas

- Ranges are byte offsets into the exact string that was searched. Searching a different string, for example the markdown source instead of the rendered text, gives wrong highlights. The app searches the rendered text of the note's view.
- A match that touches only part of a character's lower-case form widens to the whole character, so a one-letter query can highlight `İ` whole.
- `word_start` does not match in the middle of a word, so "ore" does not find `cw-core`; a query with a separator does match anywhere.
- `Finder::label` shows nothing for an empty query, and also while the finder waits for a long note to be parsed. Only a real search with no hit says "No results".
- `search_again` keeps the match number even when no match is left, so matches that come back reappear at the old number and are scrolled into view.

## See also

- [[_index]]
- [[codewiki-app]]
