//! The error of region file and world folder operations.

use std::path::PathBuf;

/// Why reading or writing region or world folder data failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RegionError {
    /// The operating system refused a read or write.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// The data does not follow the format.
    #[error("{what}: {reason}")]
    Corrupt {
        /// The file or chunk, as text.
        what: String,
        /// What is wrong.
        reason: String,
    },
    /// The chunk uses a compression orewyn does not implement.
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
    /// The chunk was written by another version of the game.
    #[error(
        "chunk ({x}, {z}) has DataVersion {found}, but this version of orewyn reads {expected}: \
         upgrading older worlds arrives in milestone 0.1.4"
    )]
    DataVersion {
        /// The chunk's x.
        x: i32,
        /// The chunk's z.
        z: i32,
        /// The `DataVersion` in the chunk.
        found: i32,
        /// The `DataVersion` that orewyn reads.
        expected: i32,
    },
    /// The request was out of range.
    #[error("{0}")]
    Invalid(String),
}

impl RegionError {
    /// The operating system's error on the file at `path`.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// `what` does not follow its format.
    pub fn corrupt(what: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::Corrupt {
            what: what.into(),
            reason: reason.into(),
        }
    }
}

/// Fails if the chunk at `(x, z)` states another `DataVersion` than `expected`.
///
/// # Errors
///
/// [`RegionError::DataVersion`] if it does.
pub fn same_version(x: i32, z: i32, found: Option<i32>, expected: i32) -> Result<(), RegionError> {
    match found {
        Some(found) if found != expected => Err(RegionError::DataVersion {
            x,
            z,
            found,
            expected,
        }),
        _ => Ok(()),
    }
}
