//! Chunk NBT to the chunk model of `orewyn-world`, and back.
//!
//! Every key of the vanilla chunk that the model does not hold goes into
//! `Chunk::opaque` and is written back unchanged.

mod boat;
mod container;
mod encode;
pub(crate) mod entities;
mod entity_list;
mod equipment;
mod extras;
mod falling;
mod generated;
mod light;
mod minecart;
mod noise_biomes;
mod placed;
pub(crate) use equipment::SLOTS as EQUIPMENT_SLOTS;
pub(super) use equipment::{dress_stand, fill_frame};
mod plugin_data;
mod points;
mod registries;
mod sections;
mod status;
mod stream;
mod structure;
mod ticks;

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::ticks::ChunkTicks;
use orewyn_shared::world::{Chunk, ChunkPos, Dimension};

pub(super) use extras::write_opaque;
pub use generated::take_entities;
pub(crate) use minecart::cart_with;
pub(crate) use placed::stand_with;
pub use registries::Registries;
pub(super) use registries::block_state;
pub use structure::structure_compound;
pub(super) use structure::structure_entity;

/// Whether reading this chunk makes its biomes from the 4x4x4 ones.
pub(crate) fn needs_biomes(nbt: &NbtCompound) -> bool {
    noise_biomes::finished_status(nbt).is_some()
}

use crate::error::AnvilError;

pub(super) fn bad(what: &str, reason: impl Into<String>) -> AnvilError {
    AnvilError::corrupt(what, reason)
}

/// Converts chunks of one dimension and one `DataVersion`.
#[derive(Debug, Clone)]
pub struct ChunkCodec {
    /// The names of blocks and biomes.
    pub registries: Registries,
    /// The height of the dimension.
    pub dimension: Dimension,
    /// The only `DataVersion` that is read and written.
    pub data_version: i32,
}

fn int(nbt: &NbtCompound, key: &str, what: &str) -> Result<i32, AnvilError> {
    match nbt.get(key) {
        Some(Nbt::Int(v)) => Ok(*v),
        _ => Err(bad(what, format!("{key} is missing or not an Int"))),
    }
}

impl ChunkCodec {
    /// Reads a chunk.
    ///
    /// # Errors
    ///
    /// Fails with [`AnvilError::DataVersion`] for another `DataVersion`, and with
    /// [`AnvilError::Corrupt`] if the chunk does not fit the model (an unknown block
    /// or biome, a bad palette, a different position or height).
    pub fn decode(&self, nbt: &NbtCompound) -> Result<Chunk, AnvilError> {
        let (x, z) = (int(nbt, "xPos", "a chunk")?, int(nbt, "zPos", "a chunk")?);
        let what = format!("chunk ({x}, {z})");
        let version = int(nbt, "DataVersion", &what)?;
        if version != self.data_version {
            return Err(AnvilError::DataVersion {
                x,
                z,
                found: version,
                expected: self.data_version,
            });
        }
        let min_section = self.dimension.min_y >> 4;
        if int(nbt, "yPos", &what)? != min_section {
            return Err(bad(
                &what,
                "yPos is not the lowest chunk section of the dimension",
            ));
        }
        // An upgraded chunk that only lacks its biomes is finished by reading it.
        let finished = noise_biomes::finished_status(nbt);
        let status = finished
            .or_else(|| nbt.get("status").and_then(Nbt::as_str))
            .and_then(status::from_name)
            .ok_or_else(|| bad(&what, "the status is missing or unknown"))?;
        let lit = matches!(nbt.get("isLightOn"), Some(Nbt::Byte(1)));
        let entries = match nbt.get("sections") {
            Some(Nbt::List(l)) => l.items(),
            _ => return Err(bad(&what, "sections is missing")),
        };
        let (sections, light) = sections::read(self, entries, lit, &what)?;
        let mut rest = nbt.clone();
        let entities = entities::read(&mut rest);
        let falling = falling::read(self, &mut rest, &what);
        let minecarts = minecart::read(&mut rest);
        let boats = boat::read(&mut rest);
        let placed = placed::read(&mut rest);
        let claims = points::claims(&rest);
        Ok(Chunk {
            pos: ChunkPos { x, z },
            dimension: self.dimension,
            status,
            sections,
            heightmaps: extras::read_heightmaps(nbt.get("Heightmaps"), self.dimension, &what)?,
            light,
            block_entities: extras::read_block_entities(nbt.get("block_entities"), &what)?,
            ticks: ChunkTicks {
                blocks: ticks::read(nbt.get("block_ticks"), ChunkPos { x, z }, &what)?,
                fluids: ticks::read(nbt.get("fluid_ticks"), ChunkPos { x, z }, &what)?,
            },
            opaque: extras::read_opaque(&rest, finished.map(|_| "retrogen")),
            falling,
            minecarts,
            boats,
            placed,
            entities,
            claims,
            data: plugin_data::read(nbt.get(plugin_data::KEY), &what)?,
            formats: self.registries.formats(),
        })
    }
}

#[cfg(test)]
mod light_tests;
#[cfg(test)]
pub(super) mod tests;
