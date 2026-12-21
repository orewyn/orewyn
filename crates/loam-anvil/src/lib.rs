//! Anvil, the world format of Java Edition: region files with chunk NBT.
//!
//! This crate reads and writes the container. It does no I/O outside the
//! world folder it is given.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod compression;
mod convert;
mod error;
mod lz4;
mod region;
mod world;

pub use compression::{Compression, MAX_DECOMPRESSED};
pub use convert::{ChunkCodec, Registries};
pub use error::AnvilError;
pub use region::{REGION_CHUNKS, RegionFile, SECTOR_BYTES};
pub use world::{Regions, WorldFolder, read_gzip_nbt};
