//! Anvil, the world format of Java Edition: region files with chunk NBT.
//!
//! This crate reads and writes the container. It does no I/O outside the
//! world folder it is given.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod compression;
mod convert;
mod error;
mod level;
mod lock;
mod lz4;
mod region;
mod storage;
mod upgrade;
mod world;

pub use compression::{Compression, MAX_DECOMPRESSED};
pub use convert::{ChunkCodec, Registries};
pub use error::AnvilError;
pub use level::LevelInfo;
pub use lock::SessionLock;
pub use region::{REGION_CHUNKS, RegionFile, SECTOR_BYTES};
pub use storage::AnvilStorage;
pub use upgrade::{Backup, RegionJob, RegionReport, Upgrade};
pub use world::{Regions, WorldFolder, read_gzip_nbt};
