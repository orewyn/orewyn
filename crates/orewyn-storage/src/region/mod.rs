//! What region files share, whatever their format: the trait, the chunk compression and the
//! error.

mod compression;
mod container;
mod error;
mod lz4;

pub use compression::{Compression, MAX_DECOMPRESSED};
pub use container::{ChunkData, RegionContainer};
pub use error::{RegionError, same_version};
