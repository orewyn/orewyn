//! Anvil, the world format of Java Edition: region files with chunk NBT.
//!
//! This crate reads and writes the container. It does no I/O outside the
//! world folder it is given.

mod block_entity;
mod compression;
mod convert;
pub mod coverage;
pub mod crafting;
pub mod entity;
mod error;
mod experience;
mod items;
mod level;
mod lock;
mod lz4;
mod players;
pub mod poi;
mod read_only;
mod region;
mod saved;
mod sidecar;
mod storage;
mod structures;
mod tag;
mod upgrade;
mod world;

pub use block_entity::block_entity_nbt;
pub use compression::{Compression, MAX_DECOMPRESSED};
pub use convert::{ChunkCodec, Registries};
pub use error::AnvilError;
pub use items::VanillaContainers;
pub use level::LevelInfo;
pub use lock::SessionLock;
pub use players::PlayerData;
pub use region::{ChunkData, REGION_CHUNKS, RegionFile, SECTOR_BYTES};
pub use saved::{AnvilBorder, AnvilClock, AnvilRules, END_CLOCK, OVERWORLD_CLOCK};
pub use sidecar::{ENTITIES_KEY, POI_KEY};
pub use storage::AnvilStorage;
pub use structures::structures_opaque;
pub use upgrade::{Backup, RegionJob, RegionReport, Upgrade};
pub use world::{Regions, WorldFolder, read_gzip_nbt};
