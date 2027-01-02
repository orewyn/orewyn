//! What region files share, whatever their format: the trait, the chunk compression and the
//! error.

mod compression;
mod container;
mod error;
mod format;
mod inflate;
mod lz4;

pub use compression::{Compression, MAX_DECOMPRESSED};
pub use container::{ChunkData, PackedChunk, RegionContainer, StagedChunk};
pub use error::{RegionError, same_version};
pub use format::{Access, OpenRegion, REGION_CHUNKS, REGION_EXTENSIONS, RegionFormat, region_key};
