//! Chunk NBT to the chunk model of `orewyn-world`, and back.
//!
//! Every key of the vanilla chunk that the model does not hold goes into
//! `Chunk::opaque` and is written back unchanged.

mod boat;
mod container;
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

use crate::model::saving::Held;
use crate::wire::nbt::{tag, write_string};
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

    /// The NBT of a chunk as a tree, for a format that changes it before it stores it.
    ///
    /// # Errors
    ///
    /// As [`Self::encode_into`].
    pub fn encode(&self, chunk: &Chunk) -> Result<NbtCompound, AnvilError> {
        let mut bytes = Vec::new();
        self.encode_into(chunk, &Held::default(), |_| Ok(()), &mut bytes)?;
        NbtCompound::decode_named(&mut bytes.as_slice())
            .map(|(_, nbt)| nbt)
            .map_err(|e| bad("a chunk", e.to_string()))
    }

    /// Appends a chunk as named-root NBT to `out`. Keys that the chunk's opaque part does not
    /// hold get the defaults of a fresh vanilla chunk, and `held` replaces parts of the chunk.
    ///
    /// The small keys are a tree, which `edit` can change. The sections, ticks, heightmaps and
    /// block entities are written from the model as they are.
    ///
    /// # Errors
    ///
    /// Fails if a block state or biome is not in the registries, the opaque part is not NBT, or
    /// `edit` fails.
    pub(crate) fn encode_into(
        &self,
        chunk: &Chunk,
        held: &Held,
        edit: impl FnOnce(&mut NbtCompound) -> Result<(), AnvilError>,
        out: &mut Vec<u8>,
    ) -> Result<(), AnvilError> {
        let what = format!("chunk ({}, {})", chunk.pos.x, chunk.pos.z);
        let mut keys = self.keys(chunk, held, &what)?;
        let had_blending = keys.get("blending_data").is_some();
        edit(&mut keys)?;
        // What `edit` adds goes to the end.
        let late = (!had_blending)
            .then(|| keys.remove("blending_data"))
            .flatten();
        out.push(tag::COMPOUND);
        write_string("", out);
        for (name, value) in keys.iter() {
            stream::value(out, name, value);
        }
        stream::sections(out, self, chunk, &what)?;
        let ticks = held.ticks.as_ref().unwrap_or(&chunk.ticks);
        stream::ticks(out, "block_ticks", &ticks.blocks);
        stream::ticks(out, "fluid_ticks", &ticks.fluids);
        stream::heightmaps(out, &chunk.heightmaps, self.dimension);
        let block_entities = extras::write_block_entities(&chunk.block_entities, &what)?;
        stream::value(out, "block_entities", &block_entities);
        if let Some(value) = late {
            stream::value(out, "blending_data", &value);
        }
        out.push(tag::END);
        Ok(())
    }

    /// Every key of the chunk that is not written straight from the model.
    fn keys(&self, chunk: &Chunk, held: &Held, what: &str) -> Result<NbtCompound, AnvilError> {
        let ChunkPos { x, z } = chunk.pos;
        chunk
            .light
            .check(chunk.sections.len())
            .map_err(|e| bad(what, e.to_string()))?;
        let mut out = NbtCompound::new()
            .with("DataVersion", Nbt::Int(self.data_version))
            .with("xPos", Nbt::Int(x))
            .with("yPos", Nbt::Int(self.dimension.min_y >> 4))
            .with("zPos", Nbt::Int(z))
            .with(
                "status",
                Nbt::String(format!("minecraft:{}", status::name(chunk.status))),
            )
            .with("isLightOn", Nbt::Byte(i8::from(chunk.light.is_lit())));
        write_opaque(&chunk.opaque, &mut out, what)?;
        if let Some(time) = held.inhabited_time {
            let time = i64::try_from(time).unwrap_or(i64::MAX);
            out.insert("InhabitedTime", Nbt::Long(time));
        }
        defaults(&mut out);
        let falling = held.falling.as_deref().or(chunk.falling.as_deref());
        falling::write(self, falling, &mut out, what)?;
        let minecarts = held.minecarts.as_deref().or(chunk.minecarts.as_deref());
        minecart::write(minecarts, &mut out, what)?;
        let boats = held.boats.as_deref().or(chunk.boats.as_deref());
        boat::write(boats, &mut out, what)?;
        placed::write(chunk.placed.as_deref(), &mut out, what)?;
        entities::write(chunk.entities.as_deref(), &mut out, what)?;
        points::write(self, chunk, &mut out);
        plugin_data::write(&chunk.data, &mut out, what)?;
        // A plugin can put a key into the opaque part that the model writes.
        for key in STREAMED {
            out.remove(key);
        }
        Ok(out)
    }
}

/// The keys that are written straight from the model.
const STREAMED: [&str; 5] = [
    "sections",
    "block_ticks",
    "fluid_ticks",
    "Heightmaps",
    "block_entities",
];

/// The keys of a fresh vanilla chunk that nothing set.
fn defaults(out: &mut NbtCompound) {
    for (key, value) in [
        ("LastUpdate", Nbt::Long(0)),
        ("InhabitedTime", Nbt::Long(0)),
        (
            "structures",
            Nbt::Compound(
                NbtCompound::new()
                    .with("starts", Nbt::Compound(NbtCompound::new()))
                    .with("References", Nbt::Compound(NbtCompound::new())),
            ),
        ),
    ] {
        if out.get(key).is_none() {
            out.insert(key, value);
        }
    }
}

#[cfg(test)]
mod light_tests;
#[cfg(test)]
pub(super) mod tests;
