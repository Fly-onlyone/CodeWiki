//! Names made from paths: a folder or a file name as a segment of a
//! qualified name. Every parser and build-file reader uses it, so it stands
//! apart from all of them.

/// Make a path component usable as a name segment.
pub(crate) fn sanitize(segment: &str) -> String {
    segment
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}
