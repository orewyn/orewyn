//! Chunk NBT to the chunk model of `orewyn-world`, and back.
//!
//! Every key of the vanilla chunk that the model does not hold goes into
//! `Chunk::opaque` and is written back unchanged.

pub(crate) mod boat;
mod container;
mod encode;
pub(crate) mod entities;
mod entity_list;
mod equipment;
mod extras;
mod falling;
mod generated;
mod leash;
mod light;
pub(crate) mod minecart;
mod noise_biomes;
mod placed;
pub(crate) use equipment::SLOTS as EQUIPMENT_SLOTS;
pub(super) use equipment::{dress_stand, fill_frame};
mod plugin_data;
mod points;
mod registries;
mod retrogen;
mod sections;
mod status;
mod stream;
mod structure;
mod ticks;

use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::ticks::ChunkTicks;
use orewyn_shared::world::{Chunk, ChunkPos, Dimension};
use retrogen::Retrogen;

pub(crate) use boat::{boat as boat_of, compound as boat_compound};
pub(super) use extras::write_opaque;
pub(crate) use falling::{compound as fall_compound, fall as fall_of};
pub use generated::take_entities;
pub(crate) use minecart::{cart as cart_of, cart_with, compound as cart_compound};
pub(crate) use placed::{
    PLUGIN_VALUES, one as placed_of, saved_entity as placed_compound, stand_with,
};
pub use registries::Registries;
pub(super) use registries::{block_palette, block_state};
pub(crate) use retrogen::needs_biomes;
pub use structure::structure_compound;
pub(super) use structure::structure_entity;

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
        let retrogen = Retrogen::of(nbt);
        // What a chunk from before 1.18 stores for its old height is made again.
        let old_height = matches!(retrogen, Some(Retrogen::BelowZero(_)));
        let no_y_pos = old_height && nbt.get("yPos").is_none();
        let min_section = self.dimension.min_y >> 4;
        if !no_y_pos && int(nbt, "yPos", &what)? != min_section {
            return Err(bad(
                &what,
                "yPos is not the lowest chunk section of the dimension",
            ));
        }
        // Reading does what a `retrogen` asks for, so the chunk has its target status.
        let status = retrogen
            .map(Retrogen::status)
            .or_else(|| nbt.get("status").and_then(Nbt::as_str))
            .and_then(status::from_name)
            .ok_or_else(|| bad(&what, "the status is missing or unknown"))?;
        let lit = !old_height && matches!(nbt.get("isLightOn"), Some(Nbt::Byte(1)));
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
            heightmaps: extras::read_heightmaps(
                nbt.get("Heightmaps").filter(|_| !old_height),
                self.dimension,
                &what,
            )?,
            light: light.into(),
            block_entities: extras::read_block_entities(nbt.get("block_entities"), &what)?.into(),
            ticks: ChunkTicks {
                blocks: ticks::read(nbt.get("block_ticks"), ChunkPos { x, z }, &what)?,
                fluids: ticks::read(nbt.get("fluid_ticks"), ChunkPos { x, z }, &what)?,
            }
            .into(),
            opaque: extras::read_opaque(&rest, retrogen.map(|_| "retrogen")).into(),
            falling,
            minecarts,
            boats,
            placed: placed.map(Into::into),
            entities: entities.map(Into::into),
            claims,
            data: plugin_data::read(nbt.get(plugin_data::KEY), &what)?.into(),
            formats: self.registries.formats(),
        })
    }
}

#[cfg(test)]
mod light_tests;
#[cfg(test)]
pub(super) mod tests;
