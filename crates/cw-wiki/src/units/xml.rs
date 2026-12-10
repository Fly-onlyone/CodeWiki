//! A small reader for the XML of C# project files.

/// Text of the first `<tag>` element of `xml`, trimmed.
pub(crate) fn xml_element<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&format!("</{tag}>"))?;
    Some(xml[start..start + end].trim())
}

/// Every element named `tag` in `xml` with its attribute text and, for one
/// that is not self-closing, its inner text.
pub(crate) fn xml_elements<'a>(xml: &'a str, tag: &str) -> Vec<(&'a str, &'a str)> {
    let open = format!("<{tag}");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(at) = rest.find(&open) {
        let after = &rest[at + open.len()..];
        // `<PackageReferenceX` is another element.
        if !after.starts_with([' ', '\t', '\r', '\n', '/', '>']) {
            rest = after;
            continue;
        }
        let Some(end) = after.find('>') else {
            break;
        };
        let head = &after[..end];
        if let Some(attributes) = head.strip_suffix('/') {
            out.push((attributes, ""));
            rest = &after[end + 1..];
            continue;
        }
        let body = &after[end + 1..];
        let close = format!("</{tag}>");
        match body.find(&close) {
            Some(stop) => {
                out.push((head, &body[..stop]));
                rest = &body[stop + close.len()..];
            }
            None => {
                out.push((head, ""));
                rest = body;
            }
        }
    }
    out
}

/// The value of attribute `name` in the attribute text of an element.
pub(crate) fn xml_attribute(attributes: &str, name: &str) -> Option<String> {
    let mut rest = attributes;
    while let Some(at) = rest.find(name) {
        let before_ok = rest[..at]
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace());
        let after = rest[at + name.len()..].trim_start();
        if before_ok && let Some(value) = after.strip_prefix('=') {
            let value = value.trim_start();
            let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let inner = &value[1..];
            return inner.find(quote).map(|end| inner[..end].to_string());
        }
        rest = &rest[at + name.len()..];
    }
    None
}
