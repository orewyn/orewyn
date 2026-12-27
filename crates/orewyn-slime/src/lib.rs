//! `slime:storage`: the Slime world format of the Paper minigame tools
//! ([ADR-0144](../../../docs/adr/ADR-0144-the-slime-format.md), which records what the format
//! description leaves open).
//!
//! Versions 9 to 13 are read and version 13 is written. A chunk is turned into the NBT of an
//! Anvil chunk and back, so [`orewyn_anvil`] stays the one converter of chunk NBT.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod chunk;
mod cursor;
mod lists;
mod sections;
mod v10;
mod v11;
mod v12;
mod v13;
mod v9;
mod write;

use std::sync::Arc;

use orewyn_anvil::ChunkCodec;
use orewyn_model::model::world_upgrade::WorldUpgrader;
use orewyn_shared::world::{Chunk, DimensionType};
use orewyn_storage::upgrade::OLDEST;

use orewyn_storage::{WorldFile, WorldImage};

/// The first two bytes of a Slime file.
const MAGIC: u16 = 0xB10B;
/// The version that is written.
const NEWEST: u8 = 13;
/// The most bytes that one compressed part of a file may expand to.
const MAX_PART: usize = 256 << 20;
/// The most chunks in one world.
const MAX_CHUNKS: usize = 1 << 16;

/// The world flags that the format description names.
mod flag {
    /// Each chunk has a POI part.
    pub const POI: u8 = 1;
    /// Each chunk has a fluid tick part.
    pub const FLUID_TICKS: u8 = 2;
    /// Each chunk has a block tick part.
    pub const BLOCK_TICKS: u8 = 4;
    /// Every flag that is understood.
    pub const KNOWN: u8 = POI | FLUID_TICKS | BLOCK_TICKS;
}

/// The Slime format of one server: the registries, the current `DataVersion` and the upgrader of
/// older worlds.
pub struct Slime {
    codec: ChunkCodec,
    upgrader: Arc<dyn WorldUpgrader>,
}

impl Slime {
    /// A format that converts chunks with `codec` and brings older worlds up with `upgrader`.
    /// The dimension of `codec` is replaced by the dimension of each world.
    #[must_use]
    pub fn new(codec: ChunkCodec, upgrader: Arc<dyn WorldUpgrader>) -> Self {
        Self { codec, upgrader }
    }

    fn codec_for(&self, dimension: &DimensionType) -> ChunkCodec {
        let mut codec = self.codec.clone();
        codec.dimension = dimension.extent;
        codec
    }

    /// The `DataVersion` of a file, if orewyn can read its chunks.
    fn check_version(&self, found: i32) -> Result<i32, String> {
        let current = self.codec.data_version;
        if found < OLDEST {
            return Err(format!(
                "the world has DataVersion {found}, from before 1.18, which orewyn does not read"
            ));
        }
        if found > current {
            return Err(format!(
                "the world has DataVersion {found}, newer than {current}, which this orewyn reads"
            ));
        }
        Ok(found)
    }
}

impl WorldFile for Slime {
    fn decode(&self, bytes: &[u8], dimension: &DimensionType) -> Result<WorldImage, String> {
        let mut input = cursor::Cursor::new(bytes);
        if input.u16()? != MAGIC {
            return Err("not a Slime file".into());
        }
        let version = input.u8()?;
        let read = match version {
            9 => v9::read,
            10 => v10::read,
            11 => v11::read,
            12 => v12::read,
            13 => v13::read,
            _ => {
                return Err(format!(
                    "Slime version {version}: orewyn reads versions 9 to {NEWEST}"
                ));
            }
        };
        let codec = self.codec_for(dimension);
        let image = read(self, &codec, &mut input)?;
        input.finish()?;
        Ok(image)
    }

    fn encode(&self, image: &WorldImage, dimension: &DimensionType) -> Result<Vec<u8>, String> {
        write::write(&self.codec_for(dimension), image)
    }

    fn losses(&self, chunk: &Chunk) -> Vec<&'static str> {
        // Only the light-only layers below and above the build height have no place.
        let edge = [chunk.light.block.first(), chunk.light.block.last()];
        let lit = edge
            .into_iter()
            .flatten()
            .any(|l| matches!(l, orewyn_shared::world::SectionLight::Data(_)));
        if lit {
            vec!["block light outside the build height"]
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests;
