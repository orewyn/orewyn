//! The chunk model: chunk sections, paletted containers, heightmaps, light, block entities and
//! the registries. It has no I/O and no threads, and it knows no Java packet types.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// What `std`'s prelude gives and `core`'s does not.
mod prelude {
    pub use alloc::borrow::ToOwned;
    pub use alloc::boxed::Box;
    pub use alloc::string::{String, ToString};
    pub use alloc::vec::Vec;
}

pub mod anvil;
pub mod behaviour;
mod bits;
mod boat;
pub mod border;
mod chunk;
mod chunk_memory;
mod chunk_saved;
pub mod cluster;
pub mod codec;
pub mod config;
pub mod db;
mod dimension;
pub mod enchanting;
mod entity;
mod error;
pub mod facts;
mod falling;
pub mod fetch;
mod flying;
mod food;
pub mod game_rules;
mod heightmap;
pub mod http;
pub mod images;
pub mod item_slots;
pub mod item_stacks;
mod light;
mod listed_advancement;
pub mod loot;
pub mod maps;
mod minecart;
pub mod mobs;
mod owner;
pub mod packed;
pub mod palette;
pub mod paths;
pub mod physics;
mod placed;
pub mod plugin_data;
pub mod poi;
pub mod portal;
mod pos;
pub mod preset;
mod prime;
pub mod profiles;
pub mod provider;
mod range;
pub mod rays;
mod registry;
mod rotation;
mod rows;
mod saved_effect;
mod score;
mod section;
mod seed;
pub mod sensors;
mod shared;
pub mod sleep;
pub mod spawning;
mod status;
mod status_effect;
pub mod structures;
pub mod tag;
pub mod telemetry;
pub mod ticks;
mod vec3;
pub mod vibrations;
pub mod weather;

pub use bits::{BitStorage, pack, unpack};
pub use boat::{BOATS, BoatKind, SavedBoat};
pub use chunk::{BlockEntity, Chunk, Formats};
pub use dimension::{Dimension, DimensionType};
pub use entity::{SavedEntity, SavedLeash, SavedLoose, SavedNatural, SavedState};
pub use error::WorldError;
pub use falling::SavedFall;
pub use flying::{SavedArrow, SavedBullet, SavedCloud, SavedRocket, SavedShot};
pub use food::Food;
pub use heightmap::{HeightmapKind, Heightmaps};
pub use light::{ChunkLight, LIGHT_BYTES, LightSection, SectionLight};
pub use listed_advancement::ListedAdvancement;
pub use minecart::{CartKind, SavedCart};
pub use owner::{MAX_BODY_HEALTH, MobBody, SavedOwner};
pub use palette::{PaletteKind, PalettedContainer, Strategy, WireView};
pub use placed::{
    Frame, PlacedBody, PlacedEntity, SavedPlaced, Stand, hanging_middle, hanging_rotation, normal,
    widening,
};
pub use pos::{BlockPos, ChunkPos};
pub use preset::Preset;
pub use range::Range;
pub use registry::{BiomeRegistry, BlockRegistry, Properties, StateInfo};
pub use rotation::Rotation;
pub use rows::{CartRow, CloudRow, LeashEndRow, LeashRow, LooseItemRow, NearMobRow};
pub use saved_effect::SavedEffect;
pub use score::Score;
pub use section::{ChunkSection, biome_index, block_index};
pub use seed::{java_hash, seed_from_text};
pub use shared::Shared;
pub use status::{Status, StatusPlan, Step};
pub use status_effect::StatusEffect;
pub use tag::{Compound, Tag};
pub use vec3::Vec3;
