---
tags: [core, codelore-app, module]
---

# Find Module

> Finding text: where a query occurs in a string, ignoring case.

## What it does

Case-insensitive text search for the app. The sidebar filter and Home's search of recent projects use it to match names and folders. Find in note (Ctrl+F) uses it to list every match in the open note, step through them, and show a counter such as 3/12.

The hard part is that lower-casing can change a string's length. The query is searched in a lower-cased copy, and each hit is mapped back to byte ranges of the original text, so callers can slice or highlight the text they own. `Finder` also keeps the user's place when the note's text is rebuilt, and when a long note has not been parsed yet.

## Source

- `crates/codelore-app/src/find.rs` — module `codelore_app::find`

## How it works

`matches` lower-cases the query, then `fold` lower-cases the text one character at a time. `fold` also records, for each byte of the result, which original character it came from.

`matches` then runs a plain substring search on the folded text and maps each hit back through the origin table. A hit that stops inside one character's lower-case form takes the whole character. Hits never overlap. An empty query finds nothing.

`first` is the first hit of `matches`. `word_start` is for folder paths. It keeps only a hit at the start of the path or right after one of `WORD_BREAKS`, so "al" does not match `AppData\Local`. A query with a slash or backslash may match anywhere. The sidebar filter and Home's search share it.

`Finder` holds the match list and a current index, and has three ways to search:

- `search`: a new note or query. It starts at the first match.
- `search_again`: the same note's text built again. It keeps the match number, or takes the last one if there are fewer. It returns true when there was no match before and there is one now, so the app scrolls to it.
- `wait`: another note whose text is not parsed yet. It forgets all matches.

`next` and `previous` wrap around. `clear` resets everything. `label` gives the counter text.

In the app, `mark_finds` paints the matches in the note's view, the current one in another color, and reveals it. `find_bar` draws the find card: a box floating in the page's top right corner, over the note, with the field, counter, previous, next and close. It does not move the text.

## Items

- `pub const WORD_BREAKS: [char; 6]` — where a word of a folder path starts: after one of these.
- `struct Folded` — `text` lower-cased one character at a time, with, for each byte of the result, the character of `text` it came from.
- `fn fold(text: &str) -> Folded` — private function, returns `Folded`; called by `matches`.
- `pub fn matches(text: &str, query: &str) -> Vec<Range<usize>>` — every place `query` occurs in `text`, ignoring case, first to last and not overlapping, as byte ranges of `text`. An empty query occurs nowhere.
- `pub fn first(text: &str, query: &str) -> Option<Range<usize>>` — the first place `query` occurs in `text`, ignoring case.
- `pub fn word_start(path: &str, query: &str) -> Option<Range<usize>>` — the first place `query` occurs in the folder path `path`, ignoring case, where a folder name, or a word in one, starts with it: the folders every path goes through, such as `AppData\Local`, would otherwise match a query as short as "al". A query that holds a separator, such as `src\api`, names a piece of the path and matches anywhere in it.
- `pub struct Finder` — where find in note stands: the matches of its query in the text it last searched, and the one it is at.

## Used by

- [[Sidebar Tree Module]] — from `folder`, `layout`
- [[codelore-app]] — from `AppView`
- [[Home Module]] — from `path_matches`

## Tested by

9 tests inline in `crates/codelore-app/src/find.rs`.

- `crates/codelore-app/src/live/tests/home.rs`

```sh
cargo test -p codelore-app find::
cargo test -p codelore-app live::tests::home::
```

## What the tests protect

Unit tests inside `crates/codelore-app/src/find.rs`, over short strings, hold these promises:

- `matches` ignores case, returns hits first to last without overlap, and finds nothing for an empty query or text.
- Every range indexes the original text on character boundaries, also when lower-casing changes a text's length (`İ`, Greek, accented and Chinese letters). A one-letter query takes the whole `İ`.
- `word_start` accepts a hit after a word break, rejects one in the middle of a word, and lets a query with a separator match anywhere.
- `Finder` steps through its matches and wraps around both ways. The counter reads `n/total`, `No results` for a search with no hit, and nothing for an empty query.
- `search_again` keeps the match number when text is rebuilt, falls back to the last match when there are fewer, and returns true only when matches appear where there were none.
- `wait` makes the counter quiet until the text arrives.

`crates/codelore-app/src/live/tests/home.rs` holds the matching as Home's project search uses it: case is ignored, name hits come before folder hits, a folder matches only where a folder name or word starts (so `al` does not match `AppData\Local`), a space, `-`, `_` or `.` starts a word, a query with a separator matches anywhere, and a blank query finds nothing.

Unprotected: the app side. Nothing checks `mark_finds`, the find card, the reveal inset below the card, or that the searched text is the rendered text of the view.

## Gotchas

- Ranges are byte offsets into the exact string that was searched. Searching a different string, for example the markdown source instead of the rendered text, gives wrong highlights. The app searches the rendered text of the note's view.
- A match that touches only part of a character's lower-case form widens to the whole character, so a one-letter query can highlight `İ` whole.
- `word_start` does not match in the middle of a word, so "ore" does not find `cl-core`; a query with a separator does match anywhere.
- `Finder::label` shows nothing for an empty query, and also while the finder waits for a long note to be parsed. Only a real search with no hit says "No results".
- `search_again` keeps the match number even when no match is left, so matches that come back reappear at the old number.
- The find card covers the top of the note. `mark_finds` sets a reveal inset on the note's view (`FIND_REVEAL_INSET`, in the vendored `gpui-base`), so a revealed match stops below the card. If the card's size changes, the constant must follow.
- In a narrow pane the field shrinks to `FIND_FIELD_MIN_WIDTH`; below that the card reaches left past the pane's edge.

## See also

- [[_index]]
- [[codelore-app]]
