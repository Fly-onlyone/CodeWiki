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
}
