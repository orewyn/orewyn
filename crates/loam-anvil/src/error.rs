//! The error of region file and world folder operations.

use std::path::PathBuf;

/// Why reading or writing Anvil data failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum AnvilError {
    /// The operating system refused a read or write.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The data does not follow the Anvil format.
    #[error("{what}: {reason}")]
    Corrupt {
        /// The file or chunk, as text.
        what: String,
        /// What is wrong.
        reason: String,
    },
    /// The chunk uses a compression Loam does not implement.
    #[error("{what}: unsupported compression type {id}")]
    UnsupportedCompression {
        /// The file or chunk, as text.
        what: String,
        /// The type byte, without the external bit.
        id: u8,
    },
    /// The chunk NBT is malformed.
    #[error("{what}: invalid NBT: {reason}")]
    Nbt {
        /// The file or chunk, as text.
        what: String,
        /// The decoder's message.
        reason: String,
    },
    /// The request was out of range.
    #[error("{0}")]
    Invalid(String),
}

impl AnvilError {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    pub(crate) fn corrupt(what: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Corrupt {
            what: what.into(),
            reason: reason.into(),
        }
    }
}
