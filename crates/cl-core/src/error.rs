//! One error type shared by the engine crates.

use std::path::PathBuf;

/// `Result` with this crate's [`Error`] as the error type.
pub type Result<T> = std::result::Result<T, Error>;

/// The error every engine crate returns.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A file operation failed; `path` is the file or folder it was on.
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    /// Data was read but is not valid, or an argument is not acceptable.
    #[error("invalid data: {0}")]
    Invalid(String),
    /// What was asked for does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// Too much is going on to run this now. Nothing was done, so the same
    /// request can be made again.
    #[error("busy: {0}")]
    Busy(String),
    /// A third-party library failed; see [`Error::external`].
    #[error("{context}: {message}")]
    External { context: String, message: String },
}

impl Error {
    /// An I/O error on `path`.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// Data or an argument that is not valid, with the reason.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    /// Something asked for that does not exist; `what` names it.
    pub fn not_found(what: impl Into<String>) -> Self {
        Self::NotFound(what.into())
    }

    /// Wrap an error from a third-party library with the operation that failed.
    pub fn external(context: impl Into<String>, err: impl std::fmt::Display) -> Self {
        Self::External {
            context: context.into(),
            message: err.to_string(),
        }
    }

    /// The error in the words a person reads: a banner, an answer of the
    /// API, the last line of a command. An [`Error::Invalid`] and an
    /// [`Error::Busy`] say why in their own words, and the prefix that tells
    /// kinds of error apart adds nothing there; every other error reads as
    /// it displays. A log keeps the whole display.
    pub fn user_message(&self) -> String {
        match self {
            Self::Invalid(text) | Self::Busy(text) => text.clone(),
            other => other.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_reads_an_invalid_error_without_its_prefix() {
        let refused = Error::invalid("notes.jsonl line 12 cannot be read by this version");
        assert_eq!(
            refused.user_message(),
            "notes.jsonl line 12 cannot be read by this version"
        );
        assert!(refused.to_string().starts_with("invalid data: "));
        assert_eq!(
            Error::not_found("note x").user_message(),
            "not found: note x"
        );
    }
}
