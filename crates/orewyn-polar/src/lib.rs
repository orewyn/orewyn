//! `polar:storage`: the Polar world format of Hollow Cube, one small file for a whole world.
//!
//! Written from `FORMAT.md` (titled v1.0, behind the code) and, where it is behind, from the
//! reference reader and writer of <https://github.com/hollow-cube/polar> at commit
//! `12568e87680591a036f8e289f2aef4b439969ac1` (2026-12-17), format version 8. The reference is
//! MIT licensed, "Copyright (c) 2023 Hollow Cube"; the version rules follow its code.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod light;
mod palette;
mod raw;
mod read;
mod states;
mod upgrade;
mod write;

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod releases;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use orewyn_model::{model, wire};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Chunk, DimensionType, HeightmapKind};

use crate::model::world_upgrade::WorldUpgrader;
use crate::storage::whole::{WorldFile, WorldImage};

// The paths that the files here know `orewyn-storage` by.
mod storage {
    pub(crate) use orewyn_storage::zstd;
    pub(crate) mod whole {
        pub(crate) use orewyn_storage::{WorldFile, WorldImage};
    }
}

/// The newest Polar format version that is read, and the one that is written.
pub const VERSION: i16 = 8;

const MAGIC: &[u8; 4] = b"Polr";
/// Most bytes of a world after decompression.
const MAX_CONTENT: usize = 512 << 20;
/// Most chunks in one file: 256 by 256, far more than a format that is loaded whole should hold.
const MAX_CHUNKS: usize = 1 << 16;
/// Most entries of one palette, as in the reference reader.
const MAX_PALETTE: usize = 4096;
/// Most UTF-16 units of a block state, biome or block entity ID.
const MAX_STRING: usize = 1024;
/// The key of `Chunk::opaque` that holds the user data of a Polar chunk.
const USER_DATA: &str = "orewyn:polar_user_data";
/// The heightmaps in the order of the bits of the Polar heightmap mask.
const HEIGHTMAPS: [HeightmapKind; 6] = [
    HeightmapKind::MotionBlocking,
    HeightmapKind::MotionBlockingNoLeaves,
    HeightmapKind::OceanFloor,
    HeightmapKind::OceanFloorWg,
    HeightmapKind::WorldSurface,
    HeightmapKind::WorldSurfaceWg,
];

/// The Polar format, as a [`WorldFile`].
pub struct Polar {
    blocks: BlockRegistry,
    biomes: BiomeRegistry,
    data_version: i32,
    upgrader: Arc<dyn WorldUpgrader>,
}

impl Polar {
    /// Polar for these registries. `data_version` is the one that is written; older data goes
    /// through `upgrader`.
    #[must_use]
    pub fn new(
        blocks: BlockRegistry,
        biomes: BiomeRegistry,
        data_version: i32,
        upgrader: Arc<dyn WorldUpgrader>,
    ) -> Self {
        Self {
            blocks,
            biomes,
            data_version,
            upgrader,
        }
    }
}

impl WorldFile for Polar {
    fn decode(&self, bytes: &[u8], dimension: &DimensionType) -> Result<WorldImage, String> {
        read::decode(self, bytes, dimension.extent)
    }

    fn encode(&self, image: &WorldImage, dimension: &DimensionType) -> Result<Vec<u8>, String> {
        write::encode(self, image, dimension.extent)
    }

    fn losses(&self, chunk: &Chunk) -> Vec<&'static str> {
        write::losses(chunk)
    }
}
