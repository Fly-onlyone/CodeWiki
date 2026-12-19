//! What is taken out of a report before it leaves the machine.
//!
//! The logs follow rules of their own (no token, key, query, prompt, LLM
//! answer or note text), but they do name folders, and a folder names its
//! repository and often the user. So every absolute path in a message, an
//! exception or a breadcrumb becomes [`PATH`]. The host name, the user, and
//! the query string, headers, cookies and body of a request are dropped. A
//! loaded program is named by its file name alone, and so is the source file
//! of a log record, which the build wrote as a path of its own machine.

use std::borrow::Cow;

use sentry::protocol::{Breadcrumb, Context, DebugImage, Event, Value};

/// What an absolute path is replaced by.
pub const PATH: &str = "<path>";

/// `event` without what must not leave the machine, tagged with the program
/// that sent it.
pub fn event(mut event: Event<'static>, program: &str) -> Event<'static> {
    event.server_name = None;
    event.user = None;
    if let Some(request) = &mut event.request {
        request.query_string = None;
        request.cookies = None;
        request.data = None;
        request.headers.clear();
        request.env.clear();
        if let Some(url) = &mut request.url {
            url.set_query(None);
            url.set_fragment(None);
        }
    }
    scrub_option(&mut event.message);
    if let Some(entry) = &mut event.logentry {
        scrub_string(&mut entry.message);
    }
    if let Some(culprit) = &mut event.culprit {
        scrub_string(culprit);
    }
    for exception in &mut event.exception.values {
        scrub_option(&mut exception.value);
    }
    for crumb in &mut event.breadcrumbs.values {
        scrub_option(&mut crumb.message);
    }
    if !event.debug_meta.images.is_empty() {
        for image in &mut event.debug_meta.to_mut().images {
            if let DebugImage::Symbolic(image) = image {
                image.name = file_name(&image.name).to_string();
                // The PDB as the linker named it: a path of the machine
                // that built the program. Sentry finds the debug file by
                // its id and its name (`codelore.pdb`, `codelore_app.pdb`,
                // the shims' `codewiki_mcp.pdb`), never by that path.
                if let Some(debug_file) = &mut image.debug_file {
                    *debug_file = file_name(debug_file).to_string();
                }
            }
        }
    }
    // The log integration names the source file of a record as the build
    // wrote it: an absolute path of the machine that built the program.
    for context in event.contexts.values_mut() {
        if let Context::Other(fields) = context {
            for (key, value) in fields.iter_mut() {
                if let Value::String(text) = value {
                    if key == "logger.file" {
                        *text = file_name(text).to_string();
                    } else {
                        scrub_string(text);
                    }
                }
            }
        }
    }
    event.tags.insert("program".into(), program.into());
    event
}

/// `breadcrumb` with the paths in its message replaced.
pub fn breadcrumb(mut breadcrumb: Breadcrumb) -> Breadcrumb {
    scrub_option(&mut breadcrumb.message);
    breadcrumb
}

fn scrub_option(text: &mut Option<String>) {
    if let Some(text) = text {
        scrub_string(text);
    }
}

fn scrub_string(text: &mut String) {
    if let Cow::Owned(scrubbed) = paths(text) {
        *text = scrubbed;
    }
}

/// The last part of a Windows or Unix path.
fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// `text` with every absolute Windows path replaced by [`PATH`]: one that
/// starts with a drive (`C:\`, `D:/`), a share (`\\server\`) or the verbatim
/// prefix (`\\?\`). A path runs to a quote, a colon, a pipe, an angle
/// bracket or a space. Past a space it goes on when one of the next three
/// words holds its separator, as in `C:\Users\Software Tester\AppData`, or
/// when one of the next eight words ends in a file extension, so that a file
/// name with spaces (`Delegation Pattern.md`) is not left behind.
/// Punctuation that ends a sentence stays outside it.
pub fn paths(text: &str) -> Cow<'_, str> {
    let mut scrubbed: Option<String> = None;
    let mut copied = 0;
    let mut at = 0;
    while at < text.len() {
        if let Some(end) = path_at(text, at) {
            let out = scrubbed.get_or_insert_with(|| String::with_capacity(text.len()));
            out.push_str(&text[copied..at]);
            out.push_str(PATH);
            copied = end;
            at = end;
        } else {
            at += text[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    match scrubbed {
        Some(mut out) => {
            out.push_str(&text[copied..]);
            Cow::Owned(out)
        }
        None => Cow::Borrowed(text),
    }
}

/// The end of the absolute path that starts at byte `at`, if one does.
fn path_at(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let before = at.checked_sub(1).map(|i| bytes[i]);
    if before.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    let rest = &bytes[at..];
    let body = if rest.starts_with(br"\\?\") {
        let rest = &rest[4..];
        if is_drive(rest) { 7 } else { 4 }
    } else if is_drive(rest) {
        3
    } else if rest.len() > 2 && rest[0] == b'\\' && rest[1] == b'\\' && is_part(rest[2]) {
        2
    } else {
        return None;
    };
    // The separator the path is written with; a share's is the backslash.
    let separator = if body == 2 || body == 4 {
        b'\\'
    } else {
        bytes[at + body - 1]
    };
    let mut end = at + body;
    loop {
        while end < bytes.len() && is_part(bytes[end]) {
            end += 1;
        }
        match continued(bytes, end, separator) {
            Some(further) => end = further,
            None => break,
        }
    }
    while end > at + body && matches!(bytes[end - 1], b'.' | b',' | b';' | b')' | b']') {
        end -= 1;
    }
    Some(end)
}

/// How many words after a space are looked at for the rest of a path, as in
/// `C:\Program Files (x86)\CodeLore`.
const WORDS_AHEAD: usize = 3;

/// How many words after a space are looked at for a file name that ends the
/// path, as in `D:\notes\Delegation Pattern.md`.
const NAME_WORDS: usize = 8;

/// Whether `word` ends in a `.` and 1 to 8 ASCII letters or digits, leaving
/// out the punctuation that ends a sentence.
fn ends_in_extension(word: &[u8]) -> bool {
    let mut len = word.len();
    while len > 0 && matches!(word[len - 1], b'.' | b',' | b';' | b')' | b']') {
        len -= 1;
    }
    let word = &word[..len];
    word.iter().rposition(|b| *b == b'.').is_some_and(|dot| {
        let extension = &word[dot + 1..];
        (1..=8).contains(&extension.len()) && extension.iter().all(u8::is_ascii_alphanumeric)
    })
}

/// Where a path that stopped at a space at `end` goes on to: the end of the
/// first of the next [`WORDS_AHEAD`] words that holds its `separator`, or of
/// the first of the next [`NAME_WORDS`] words that ends in a file extension
/// (a `.` and 1 to 8 letters or digits). `None` when none does and the path
/// ends at `end`.
fn continued(bytes: &[u8], end: usize, separator: u8) -> Option<usize> {
    let mut probe = end;
    for index in 0..NAME_WORDS {
        if bytes.get(probe) != Some(&b' ') {
            return None;
        }
        let start = probe + 1;
        let len = bytes[start..].iter().take_while(|b| is_part(**b)).count();
        if len == 0 {
            return None;
        }
        probe = start + len;
        let word = &bytes[start..probe];
        if (index < WORDS_AHEAD && word.contains(&separator)) || ends_in_extension(word) {
            return Some(probe);
        }
    }
    None
}

/// A drive and a separator: `C:\` or `C:/`.
fn is_drive(bytes: &[u8]) -> bool {
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

/// Whether `byte` can be part of a path. Spaces are handled by the caller.
fn is_part(byte: u8) -> bool {
    !byte.is_ascii_whitespace()
        && !matches!(
            byte,
            b'"' | b'\'' | b'`' | b'<' | b'>' | b'|' | b':' | b'*' | b'?'
        )
}

#[cfg(test)]
mod tests {
    use sentry::protocol::{Exception, LogEntry, Request, SymbolicDebugImage, User, Values};

    use super::*;

    fn scrubbed(text: &str) -> String {
        paths(text).into_owned()
    }

    #[test]
    fn a_path_becomes_a_placeholder() {
        assert_eq!(
            scrubbed(r"opened D:\Work\secret\src\main.rs in 3 ms"),
            "opened <path> in 3 ms"
        );
        assert_eq!(
            scrubbed("sync of D:/Work/secret done"),
            "sync of <path> done"
        );
        assert_eq!(scrubbed(r"cloned \\server\share\repo."), "cloned <path>.");
        assert_eq!(scrubbed(r"\\?\C:\Users\me\x.txt"), "<path>");
        assert_eq!(scrubbed(r"C:\Users\me"), "<path>");
    }

    #[test]
    fn a_folder_name_with_a_space_stays_inside_the_path() {
        assert_eq!(
            scrubbed(r"could not read C:\Users\Software Tester\AppData\x.txt: denied"),
            "could not read <path>: denied"
        );
        assert_eq!(
            scrubbed(r"in C:\Program Files (x86)\CodeLore\codelore.exe now"),
            "in <path> now"
        );
        assert_eq!(scrubbed(r"from C:\a to D:\b"), "from <path> to <path>");
    }

    #[test]
    fn a_file_name_with_spaces_does_not_leak() {
        let tail = ": The system cannot find the file specified.";
        for original in [
            r"D:\repo\obsidian\03-Patterns\Delegation Pattern.md",
            "D:/repo/obsidian/03-Patterns/Delegation Pattern.md",
            r"\\?\D:\repo\obsidian\03-Patterns\Delegation Pattern.md",
        ] {
            assert_eq!(
                scrubbed(&format!("I/O error at {original}{tail}")),
                format!("I/O error at <path>{tail}")
            );
        }
        assert_eq!(
            scrubbed(r"D:\v\How the Sync Job Works.md: gone"),
            "<path>: gone"
        );
        assert_eq!(
            scrubbed(r"D:\v\02-Patterns (old)\Factory Pattern.md: x"),
            "<path>: x"
        );
        assert_eq!(scrubbed(r"read D:\v\Service Auth.md."), "read <path>.");
    }

    #[test]
    fn text_without_an_extension_in_reach_ends_the_path_at_the_space() {
        assert_eq!(
            scrubbed(r"update of \\?\C:\Users\x\repo failed after 500 ms: invalid data"),
            "update of <path> failed after 500 ms: invalid data"
        );
    }

    #[test]
    fn quoted_and_escaped_paths_are_found() {
        assert_eq!(
            scrubbed(r#"open "C:\\Users\\PC\\notes.md": not found"#),
            r#"open "<path>": not found"#
        );
        assert_eq!(scrubbed(r"('D:\repo', 3)"), "('<path>', 3)");
        assert_eq!(scrubbed(r"[C:\a\b]"), "[<path>]");
    }

    #[test]
    fn what_is_not_a_path_is_left_alone() {
        for text in [
            "GET /v1/repos/3/notes 200 in 12 ms",
            "http://127.0.0.1:7777/v1/health",
            "at 10:30 the job ended",
            "a:b and c: d",
            "ratio 3:4",
            r"a lone \ and \\",
            "No path here",
            "",
        ] {
            assert!(matches!(paths(text), Cow::Borrowed(_)), "{text}");
        }
    }

    #[test]
    fn text_around_a_path_keeps_its_characters() {
        assert_eq!(
            scrubbed(r"日本 C:\データ\x — fertig"),
            "日本 <path> — fertig"
        );
    }

    fn image(name: &str) -> DebugImage {
        image_with(name, "codelore.pdb")
    }

    fn image_with(name: &str, debug_file: &str) -> DebugImage {
        DebugImage::Symbolic(SymbolicDebugImage {
            name: name.into(),
            arch: None,
            image_addr: 0.into(),
            image_size: 0,
            image_vmaddr: 0.into(),
            id: Default::default(),
            code_id: None,
            debug_file: Some(debug_file.into()),
        })
    }

    #[test]
    fn a_debug_file_keeps_only_its_name() {
        let mut event = Event::default();
        event.debug_meta.to_mut().images = vec![
            image_with(
                r"C:\Users\me\AppData\Local\Programs\CodeWiki\codelore-app.exe",
                r"D:\a\CodeLore\CodeLore\target\release\deps\codelore_app.pdb",
            ),
            image_with(
                r"C:\Users\me\AppData\Local\Programs\CodeWiki\codewiki-mcp.exe",
                r"D:\a\CodeLore\CodeLore\target\release\deps\codewiki_mcp.pdb",
            ),
            image_with(r"C:\Users\me\codelore.exe", "codelore.pdb"),
        ];
        let event = super::event(event, "app");
        let files: Vec<(&str, Option<&str>)> = event
            .debug_meta
            .images
            .iter()
            .map(|image| match image {
                DebugImage::Symbolic(image) => (image.name.as_str(), image.debug_file.as_deref()),
                _ => ("", None),
            })
            .collect();
        assert_eq!(
            files,
            [
                ("codelore-app.exe", Some("codelore_app.pdb")),
                ("codewiki-mcp.exe", Some("codewiki_mcp.pdb")),
                ("codelore.exe", Some("codelore.pdb")),
            ]
        );
    }

    #[test]
    fn the_source_file_of_a_log_record_keeps_only_its_name() {
        let mut event = Event::default();
        event.contexts.insert(
            "Rust Log Metadata".into(),
            Context::Other(
                [
                    (
                        "logger.file".to_string(),
                        Value::from(r"D:\packages\cargo\registry\src\gpui\src\window.rs"),
                    ),
                    ("logger.line".to_string(), Value::from(700)),
                    (
                        "logger.note".to_string(),
                        Value::from(r"read C:\Users\me\a.txt"),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        );

        let event = super::event(event, "app");
        let Some(Context::Other(fields)) = event.contexts.get("Rust Log Metadata") else {
            panic!("the context is gone");
        };
        assert_eq!(fields["logger.file"], "window.rs");
        assert_eq!(fields["logger.line"], 700);
        assert_eq!(fields["logger.note"], "read <path>");
    }

    #[test]
    fn a_report_keeps_no_host_user_request_data_or_folder() {
        let mut event = Event {
            server_name: Some("DESKTOP-OWNER".into()),
            user: Some(User {
                username: Some("me".into()),
                ..Default::default()
            }),
            request: Some(Request {
                url: "http://127.0.0.1:7777/v1/repos/1/search?q=secret#top"
                    .parse()
                    .ok(),
                query_string: Some("q=secret".into()),
                cookies: Some("a=b".into()),
                data: Some("{\"text\":\"note\"}".into()),
                headers: [("authorization".to_string(), "Bearer t".to_string())]
                    .into_iter()
                    .collect(),
                ..Default::default()
            }),
            message: Some(r"sync of D:\Work\secret failed".into()),
            logentry: Some(LogEntry {
                message: r"read C:\Users\me\a.txt".into(),
                params: vec![],
            }),
            exception: Values {
                values: vec![Exception {
                    ty: "panic".into(),
                    value: Some(r"called unwrap on D:\x\y".into()),
                    ..Default::default()
                }],
            },
            breadcrumbs: Values {
                values: vec![Breadcrumb {
                    message: Some(r"opened D:\Work\secret".into()),
                    ..Default::default()
                }],
            },
            ..Default::default()
        };
        event.debug_meta.to_mut().images = vec![
            image(r"C:\Users\me\AppData\Local\Programs\CodeLore\codelore.exe"),
            image(r"C:\Windows\System32\ntdll.dll"),
        ];

        let event = super::event(event, "backend");
        assert_eq!(event.server_name, None);
        assert!(event.user.is_none());
        let request = event.request.unwrap();
        assert_eq!(request.query_string, None);
        assert_eq!(request.cookies, None);
        assert_eq!(request.data, None);
        assert!(request.headers.is_empty());
        assert_eq!(
            request.url.unwrap().as_str(),
            "http://127.0.0.1:7777/v1/repos/1/search"
        );
        assert_eq!(event.message.as_deref(), Some("sync of <path> failed"));
        assert_eq!(event.logentry.unwrap().message, "read <path>");
        assert_eq!(
            event.exception.values[0].value.as_deref(),
            Some("called unwrap on <path>")
        );
        assert_eq!(
            event.breadcrumbs.values[0].message.as_deref(),
            Some("opened <path>")
        );
        let names: Vec<&str> = event
            .debug_meta
            .images
            .iter()
            .map(|image| match image {
                DebugImage::Symbolic(image) => image.name.as_str(),
                _ => "",
            })
            .collect();
        assert_eq!(names, ["codelore.exe", "ntdll.dll"]);
        assert_eq!(
            event.tags.get("program").map(String::as_str),
            Some("backend")
        );
    }

    #[test]
    fn a_breadcrumb_loses_its_paths() {
        let crumb = breadcrumb(Breadcrumb {
            message: Some(
                r"backend started; logs in C:\Users\me\AppData\Local\CodeLore\logs".into(),
            ),
            ..Default::default()
        });
        assert_eq!(
            crumb.message.as_deref(),
            Some("backend started; logs in <path>")
        );
    }
}
