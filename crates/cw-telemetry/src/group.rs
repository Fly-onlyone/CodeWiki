//! How reports are grouped into issues.

use std::borrow::Cow;

use sentry::protocol::Event;

/// Sets the fingerprint of `event` so that each kind of logged failure is an
/// issue of its own.
///
/// The log integration makes an event from an Error record with no exception,
/// and every such event carries the stack of the thread that logged it. All
/// failures logged at one call site then share one stack, Sentry groups by
/// stack and ignores the message, and resolving that one issue hides every
/// new failure. So an event with a message adds the [`shape`] of the message
/// to the default fingerprint. An event with an exception (a panic) keeps the
/// default. Call this after [`crate::scrub::event`], so that only scrubbed
/// text is used.
pub fn fingerprint(event: &mut Event<'static>) {
    if !event.exception.values.is_empty() {
        return;
    }
    let message = event
        .message
        .as_deref()
        .or_else(|| event.logentry.as_ref().map(|entry| entry.message.as_str()));
    if let Some(message) = message {
        let shape = shape(message);
        event.fingerprint = Cow::Owned(vec![Cow::Borrowed("{{ default }}"), Cow::Owned(shape)]);
    }
}

/// `message` with every run of ASCII digits replaced by `N`.
pub fn shape(message: &str) -> String {
    let mut shape = String::with_capacity(message.len());
    let mut in_digits = false;
    for c in message.chars() {
        if c.is_ascii_digit() {
            if !in_digits {
                shape.push('N');
            }
            in_digits = true;
        } else {
            shape.push(c);
            in_digits = false;
        }
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentry::protocol::{Exception, LogEntry, Values};

    fn with_message(message: &str) -> Event<'static> {
        Event {
            message: Some(message.into()),
            ..Default::default()
        }
    }

    fn parts(event: &Event<'static>) -> Vec<String> {
        event
            .fingerprint
            .iter()
            .map(|part| part.to_string())
            .collect()
    }

    fn grouped(mut event: Event<'static>) -> Vec<String> {
        fingerprint(&mut event);
        parts(&event)
    }

    #[test]
    fn messages_differing_only_in_digits_group_together() {
        let a = grouped(with_message("parsing notes.jsonl line 232 column 101"));
        let b = grouped(with_message("parsing notes.jsonl line 9 column 4"));
        assert_eq!(a, b);
    }

    #[test]
    fn different_failures_group_apart_and_keep_the_default() {
        let a = grouped(with_message(
            "request failed: parsing notes.jsonl line 232: unknown variant `suite`",
        ));
        let b = grouped(with_message(
            "request failed: note concepts/a: its file is gone from the vault",
        ));
        assert_ne!(a, b);
        assert_eq!(a[0], "{{ default }}");
        assert_eq!(b[0], "{{ default }}");
    }

    #[test]
    fn an_event_with_an_exception_keeps_the_default() {
        let mut event = with_message("panicked at line 3");
        event.exception = Values {
            values: vec![Exception::default()],
        };
        assert_eq!(grouped(event), parts(&Event::default()));
    }

    #[test]
    fn an_event_without_a_message_keeps_the_default() {
        assert_eq!(grouped(Event::default()), parts(&Event::default()));
    }

    #[test]
    fn the_log_entry_stands_in_for_a_missing_message() {
        let event = Event {
            logentry: Some(LogEntry {
                message: "failed at line 12".into(),
                params: vec![],
            }),
            ..Default::default()
        };
        assert_eq!(grouped(event), ["{{ default }}", "failed at line N"]);
    }

    #[test]
    fn shape_replaces_digit_runs_only() {
        assert_eq!(shape("line 232 col 1: a2b"), "line N col N: aNb");
    }
}
