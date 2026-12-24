---
tags: [core, cl-telemetry, module]
---

# Scrub Module

> What is taken out of a report before it leaves the machine.

## What it does

Removes private data from an error report before it leaves the machine. The logs follow their own rules: no token, key, query, prompt, LLM answer or note text. But they do name folders, and a folder names its repository and often the user. So every absolute path in a message, an exception or a breadcrumb is replaced by the placeholder `<path>` (the constant `PATH`). The host name, the user, and the query string, headers, cookies and body of a request are dropped. A loaded program, and its debug file, are named by file name alone, and so is the source file of a log record.

## Source

- `crates/cl-telemetry/src/scrub.rs` — module `cl_telemetry::scrub`

## How it works

`event` clears the server name and user. It strips the request's query, cookies, body, headers and environment, and cuts the query and fragment from its URL. It then runs `scrub_string` over the message, log entry, culprit, exception values and breadcrumb messages. For each debug image it cuts both the program name and the debug file (the PDB, which the linker names with a path of the build machine) to the file name.

The log integration adds a context of free-form fields (`Context::Other`) to each event. It names the record's source file as the build wrote it: an absolute path of the machine that built the program. So `event` keeps only the file name of the field `logger.file`, and runs `scrub_string` over every other string value of such a context. Values that are not strings, such as `logger.line`, stay as they are.

At last `event` tags the event with the program name. `breadcrumb` scrubs one breadcrumb message.

`paths` scans the text and, at each position, asks `path_at` whether an absolute Windows path starts there. Three forms count: a drive (`C:\` or `D:/`), a share (`\\server\`) and the verbatim prefix (`\\?\`). The path runs until a quote, colon, pipe, angle bracket or space. Past a space, `continued` looks ahead. If one of the next three words holds the path's separator, the path goes on. If one of the next eight words ends in a file extension, the path goes on to that word, so a file name with spaces is not left behind. Trailing sentence punctuation stays outside the path. If nothing matches, `paths` returns the input without copying.

## Items

- `pub const PATH: &str` — what an absolute path is replaced by.
- `pub fn event(mut event: Event<'static>, program: &str) -> Event<'static>` — `event` without what must not leave the machine, tagged with the program that sent it.
- `pub fn breadcrumb(mut breadcrumb: Breadcrumb) -> Breadcrumb` — `breadcrumb` with the paths in its message replaced.
- `fn scrub_option(text: &mut Option<String>)` — private function; called by `breadcrumb`, `event`.
- `fn scrub_string(text: &mut String)` — private function; called by `event`, `scrub_option`.
- `fn file_name(path: &str) -> &str` — the last part of a Windows or Unix path.
- `pub fn paths(text: &str) -> Cow<'_, str>` — `text` with every absolute Windows path replaced by `PATH`: one that starts with a drive (`C:\`, `D:/`), a share (`\\server\`) or the verbatim prefix (`\\?\`). A path runs to a quote, a colon, a pipe, an angle bracket or a space. Past a space it goes on when one of the next three words holds its separator, as in `C:\Users\Software Tester\AppData`, or when one of the next eight words ends in a file extension, so that a file name with spaces (`Delegation Pattern.md`) is not left behind. Punctuation that ends a sentence stays outside it.
- `fn path_at(text: &str, at: usize) -> Option<usize>` — the end of the absolute path that starts at byte `at`, if one does.
- `const WORDS_AHEAD: usize` — how many words after a space are looked at for the rest of a path, as in `C:\Program Files (x86)\CodeLore`.
- `const NAME_WORDS: usize` — how many words after a space are looked at for a file name that ends the path, as in `D:\notes\Delegation Pattern.md`.
- `fn ends_in_extension(word: &[u8]) -> bool` — whether `word` ends in a `.` and 1 to 8 ASCII letters or digits, leaving out the punctuation that ends a sentence.
- `fn continued(bytes: &[u8], end: usize, separator: u8) -> Option<usize>` — where a path that stopped at a space at `end` goes on to: the end of the first of the next `WORDS_AHEAD` words that holds its `separator`, or of the first of the next `NAME_WORDS` words that ends in a file extension (a `.` and 1 to 8 letters or digits). `None` when none does and the path ends at `end`.
- `fn is_drive(bytes: &[u8]) -> bool` — A drive and a separator: `C:\` or `C:/`.
- `fn is_part(byte: u8) -> bool` — whether `byte` can be part of a path. Spaces are handled by the caller.

## Used by

- [[cl-telemetry]] — from `start`

## Tested by

11 tests inline in `crates/cl-telemetry/src/scrub.rs`.

- `crates/codelore-app/src/settings_pages/tests/mod.rs`

```sh
cargo test -p cl-telemetry --lib scrub::
cargo test -p codelore-app settings_pages::tests::
```

## What the tests protect

The inline tests hold the privacy promise of a report:

- `paths` replaces absolute Windows paths with the placeholder: drive paths with either slash, shares, the verbatim prefix, quoted and escaped paths, paths in brackets or tuples, and a folder name with a space inside it. Sentence punctuation after a path stays outside it.
- A file name with spaces, such as a note title, does not leak its tail. A path with no extension in reach ends at the space.
- Text that only looks like a path is returned untouched and uncopied: URLs, clock times, ratios, a lone backslash, empty text. Text around a path in other scripts keeps its characters.
- `event` drops the host name, the user, and the request's query, cookies, body and headers, and the URL's query and fragment. It scrubs the message, log entry, exception values and breadcrumb messages, cuts loaded program names and their debug files to file names, and tags the program.
- The source file of a log record keeps only its name, while other fields of that context are scrubbed and numbers stay.
- `breadcrumb` loses its paths.

The settings page tests of the desktop app run no scrubbing code. They check what the user is told and offered: error reports are off until turned on, the page promises that a report never holds a file path, note text, a search query or a key, and the switch cannot be used when the build or the environment decides.

Unprotected: Unix-style paths (the module does not handle them, and no test says so), the limits of the look-ahead, the culprit field, the request environment, and anything a log message holds that is not a path, such as a secret.

## Gotchas

- Only Windows-style absolute paths are found. A Unix path such as `/home/me/x` is not replaced.
- A path that follows a letter, digit or underscore is not taken as a path start. This keeps text such as `abC:\` from matching.
- A space inside a path is only followed when a separator shows up within three words, or a word with a file extension within eight. A path whose folder name has many spaces and no separator nearby can be cut short, leaving the tail.
- A word that ends in a dot and letters, such as a sentence that follows a path after a space, can be taken as the file name and swallowed with the path.
- Scrubbing is a text rule, not a guarantee. Keep secrets out of log messages in the first place.

## See also

- [[_index]]
- [[cl-telemetry]]
