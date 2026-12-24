use std::path::PathBuf;

/// What went wrong while loading advancements or player files.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The data was extracted by another version of `extract-data`.
    #[error(transparent)]
    Stale(#[from] crate::extraction::Stale),
    /// A file or directory could not be read.
    #[error("reading {path}: {source}")]
    Io {
        /// The file or directory.
        path: PathBuf,
        /// The operating system's error.
        source: std::io::Error,
    },
    /// Text was not valid JSON.
    #[error("{context}: {source}")]
    Json {
        /// What was being read.
        context: String,
        /// The parser's error.
        source: serde_json::Error,
    },
    /// JSON had the wrong shape or broke a rule.
    #[error("{context}: {reason}")]
    Invalid {
        /// What was being read.
        context: String,
        /// What is wrong with it.
        reason: String,
    },
}

impl Error {
    pub(crate) fn invalid(context: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Invalid {
            context: context.into(),
            reason: reason.into(),
        }
    }
}
