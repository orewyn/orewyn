//! Why the spawn data cannot be read.

use std::path::PathBuf;

/// The spawn data cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum SpawnDataError {
    /// A file is missing or unreadable.
    #[error("reading {}: {source}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// A file does not hold what it should.
    #[error("{}: {reason}", path.display())]
    Content {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        reason: String,
    },
}
