//! Anvil, the world format of Java Edition: region files with chunk NBT. Linear is the same
//! world folder with other terrain region files.
//!
//! This crate reads and writes the container. It does no I/O outside the
//! world folder it is given.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

// The paths that the modules here know the crates below by.
use orewyn_behaviour as vanilla;
use orewyn_model::{model, version, wire};

mod advancements;
mod block_data;
mod book;
mod container;
mod convert;
pub mod crafting;
mod dimensions;
mod effects;
pub mod entity;
mod experience;
mod exposure;
mod food;
mod items;
mod level;
mod links;
mod locator_icon;
mod lock;
mod nbt_data;
mod players;
pub mod poi;
mod read_only;
mod region;
mod saved;
mod sidecar;
mod stamp;
mod statistics;
mod storage;
mod structures;
mod tag;
mod template;
mod upgrade;
mod world;

// The paths that the modules here know the shared parts of region files by.
mod compression {
    pub(super) use orewyn_storage::region::{Compression, MAX_DECOMPRESSED, PackedChunk};
}
mod error {
    pub(super) use orewyn_storage::region::{RegionError as AnvilError, same_version};
}

pub use container::{Access, RegionFormat};
pub use convert::structure_compound;
pub use convert::{ChunkCodec, Registries, take_entities};
pub use items::VanillaContainers;
pub use level::LevelInfo;
pub use links::check as check_links;
pub use lock::SessionLock;
pub use nbt_data::AnvilCommandStorage;
pub use orewyn_storage::region::{
    Compression, MAX_DECOMPRESSED, RegionContainer, RegionError as AnvilError,
};
pub use players::PlayerData;
pub use players::{
    ProgressFile, decode_player, encode_player, player_file_nbt, player_nbt, player_of_nbt,
    player_values, progress_text, with_player_values, with_progress_text,
};
pub use region::{ChunkData, REGION_CHUNKS, RegionFile, SECTOR_BYTES};
pub use saved::{
    AnvilBorder, AnvilClock, AnvilMaps, AnvilRules, AnvilScoreboard, AnvilTickets, AnvilValues,
    AnvilWeather, END_CLOCK, OVERWORLD_CLOCK,
};
pub use sidecar::{ENTITIES_KEY, POI_KEY};
pub use storage::AnvilStorage;
pub use structures::structures_opaque;
pub use template::from_json::parse_structure_json;
pub use template::json::{structure_file_json, structure_json, template_json, typed_entries};
pub use template::{parse_structure, read_structure, structure_bytes, write_structure};
pub use upgrade::{Backup, RegionJob, RegionReport, Upgrade};
pub use world::{Regions, WorldFolder, read_gzip_nbt};
#[cfg(test)]
mod link_tests;
#[cfg(test)]
mod size_tests;
#[cfg(all(test, unix))]
mod sync_tests;
