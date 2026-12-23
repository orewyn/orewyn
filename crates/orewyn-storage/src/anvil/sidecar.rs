//! The entity and POI region files beside the terrain. orewyn runs neither, so they travel in the
//! chunk NBT under [`ENTITIES_KEY`] and [`POI_KEY`], end in `Chunk::opaque`, and go back to their
//! own files.

use orewyn_protocol::{Nbt, NbtCompound};
use orewyn_world::ChunkPos;

use crate::anvil::compression::Compression;
use crate::anvil::error::AnvilError;
use crate::anvil::world::{Regions, WorldFolder};

/// The key of a chunk's entities: the `Entities` list of an entity chunk.
pub const ENTITIES_KEY: &str = "orewyn:entities";
/// The key of a chunk's points of interest: the `Sections` compound of a POI chunk.
pub const POI_KEY: &str = "orewyn:poi";

/// The entity and POI regions of one dimension.
pub(crate) struct Sidecars {
    entities: Regions,
    poi: Regions,
}

impl Sidecars {
    pub(crate) fn open(
        folder: &WorldFolder,
        dimension: &str,
        read_only: bool,
    ) -> Result<Self, AnvilError> {
        let part = |name| {
            if read_only {
                folder.part_read_only(dimension, name)
            } else {
                folder.part(dimension, name)
            }
        };
        Ok(Self {
            entities: part("entities")?,
            poi: part("poi")?,
        })
    }

    /// Adds the entities and POI of the chunk to its NBT. An entry of another `DataVersion` is
    /// left alone on disk: vanilla upgrades these files only when it rewrites them.
    pub(crate) fn join(
        &mut self,
        pos: ChunkPos,
        data_version: i32,
        chunk: &mut NbtCompound,
    ) -> Result<(), AnvilError> {
        for (regions, from, to) in [
            (&mut self.entities, "Entities", ENTITIES_KEY),
            (&mut self.poi, "Sections", POI_KEY),
        ] {
            if let Some(mut entry) = regions.read_nbt(pos.x, pos.z)?
                && entry.get("DataVersion") == Some(&Nbt::Int(data_version))
                && let Some(value) = entry.remove(from)
            {
                chunk.insert(to, value);
            }
        }
        Ok(())
    }

    /// Moves the entities and POI of an encoded chunk to their files.
    pub(crate) fn split(
        &mut self,
        pos: ChunkPos,
        data_version: i32,
        chunk: &mut NbtCompound,
        now: u32,
    ) -> Result<(), AnvilError> {
        for (regions, from, to) in [
            (&mut self.entities, ENTITIES_KEY, "Entities"),
            (&mut self.poi, POI_KEY, "Sections"),
        ] {
            let Some(value) = chunk.remove(from) else {
                continue;
            };
            let mut entry = NbtCompound::new()
                .with("DataVersion", Nbt::Int(data_version))
                .with(to, value);
            if to == "Entities" {
                entry.insert("Position", Nbt::IntArray(vec![pos.x, pos.z]));
            }
            let mut bytes = Vec::new();
            entry.encode_named("", &mut bytes);
            regions.write_chunk(pos.x, pos.z, &bytes, Compression::Zlib, now)?;
        }
        Ok(())
    }
}
