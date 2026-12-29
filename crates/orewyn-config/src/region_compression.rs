//! The values of `worlds.region-file-compression`.

use serde::{Deserialize, Serialize};

/// How chunks are compressed in region files, vanilla's `region-file-compression`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegionCompression {
    /// zlib.
    #[default]
    Deflate,
    /// LZ4: larger files, less work.
    Lz4,
    /// No compression.
    None,
}
