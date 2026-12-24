//! Why the vanilla data could not become loot tables.

use std::path::PathBuf;

/// A load error: it names the file or the table and what was wrong.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LootError {
    /// A file or folder could not be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A file is not JSON.
    #[error("{path} is not valid JSON: {source}")]
    Parse {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: serde_json::Error,
    },
    /// The data was extracted by another version of `extract-data`.
    #[error(transparent)]
    Stale(#[from] crate::extraction::Stale),
    /// A value has the wrong shape or names something that does not exist.
    #[error("{at}: {what}")]
    Invalid {
        /// The table or file.
        at: String,
        /// What is wrong.
        what: String,
    },
    /// The data uses a type or a key that the engine does not implement.
    #[error("{at}: unsupported {kind} `{name}`")]
    Unsupported {
        /// The table or file.
        at: String,
        /// `function`, `condition`, `entry`, `number provider` or `key`.
        kind: &'static str,
        /// The type or key.
        name: String,
    },
}

impl LootError {
    pub(crate) fn invalid(at: &str, what: impl Into<String>) -> Self {
        Self::Invalid {
            at: at.to_owned(),
            what: what.into(),
        }
    }

    pub(crate) fn unsupported(at: &str, kind: &'static str, name: &str) -> Self {
        Self::Unsupported {
            at: at.to_owned(),
            kind,
            name: name.to_owned(),
        }
    }
}
