//! Chunk NBT to the chunk model of `loam-world`, and back.
//!
//! Every key of the vanilla chunk that the model does not hold goes into
//! `Chunk::opaque` and is written back unchanged.

mod container;
mod extras;
mod light;
mod noise_biomes;
mod registries;
mod sections;

use loam_protocol::{Nbt, NbtCompound};
use loam_world::{Chunk, ChunkLight, ChunkPos, Dimension, Status};

pub use registries::Registries;

/// Whether reading this chunk makes its biomes from the 4x4x4 ones.
pub(crate) fn needs_biomes(nbt: &NbtCompound) -> bool {
    noise_biomes::finished_status(nbt).is_some()
}

use crate::error::AnvilError;

fn bad(what: &str, reason: impl Into<String>) -> AnvilError {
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

/// The vanilla status names that the model has no step for, and where they map.
fn status_from_name(name: &str) -> Option<Status> {
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    match short {
        // Chunks that only have structure data have no terrain yet.
        "structure_starts" | "structure_references" => Some(Status::Empty),
        "initialize_light" => Some(Status::Features),
        "spawn" => Some(Status::Light),
        other => Status::from_name(other),
    }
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
            .and_then(status_from_name)
            .ok_or_else(|| bad(&what, "the status is missing or unknown"))?;
        let lit = matches!(nbt.get("isLightOn"), Some(Nbt::Byte(1)));
        let entries = match nbt.get("sections") {
            Some(Nbt::List(l)) => l.items(),
            _ => return Err(bad(&what, "sections is missing")),
        };
        let (sections, light) = sections::read(self, entries, lit, &what)?;
        Ok(Chunk {
            pos: ChunkPos { x, z },
            dimension: self.dimension,
            status,
            sections,
            heightmaps: extras::read_heightmaps(nbt.get("Heightmaps"), self.dimension, &what)?,
            light,
            block_entities: extras::read_block_entities(nbt.get("block_entities"), &what)?,
            opaque: extras::read_opaque(nbt, finished.map(|_| "retrogen")),
            formats: self.registries.formats(),
        })
    }

    /// Writes a chunk. Keys that the chunk's opaque part does not hold get the
    /// defaults of a fresh vanilla chunk.
    ///
    /// # Errors
    ///
    /// Fails if a block state or biome is not in the registries, or the opaque part
    /// is not NBT.
    pub fn encode(&self, chunk: &Chunk) -> Result<NbtCompound, AnvilError> {
        let ChunkPos { x, z } = chunk.pos;
        let what = format!("chunk ({x}, {z})");
        chunk
            .light
            .check(chunk.sections.len())
            .map_err(|e| bad(&what, e.to_string()))?;
        let mut out = NbtCompound::new()
            .with("DataVersion", Nbt::Int(self.data_version))
            .with("xPos", Nbt::Int(x))
            .with("yPos", Nbt::Int(self.dimension.min_y >> 4))
            .with("zPos", Nbt::Int(z))
            .with(
                "status",
                Nbt::String(format!("minecraft:{}", chunk.status.name())),
            )
            .with("isLightOn", Nbt::Byte(i8::from(light_is_on(&chunk.light))));
        extras::write_opaque(&chunk.opaque, &mut out, &what)?;
        defaults(&mut out);
        out.insert("sections", sections::write(self, chunk, &what)?);
        out.insert(
            "Heightmaps",
            Nbt::Compound(extras::write_heightmaps(&chunk.heightmaps, self.dimension)),
        );
        out.insert(
            "block_entities",
            extras::write_block_entities(&chunk.block_entities, &what)?,
        );
        Ok(out)
    }
}

fn light_is_on(light: &ChunkLight) -> bool {
    light.is_lit()
}

/// The keys of a fresh vanilla chunk that nothing set.
fn defaults(out: &mut NbtCompound) {
    let empty = || Nbt::List(loam_protocol::NbtList::default());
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
        ("block_ticks", empty()),
        ("fluid_ticks", empty()),
    ] {
        if out.get(key).is_none() {
            out.insert(key, value);
        }
    }
}

#[cfg(test)]
mod tests;
