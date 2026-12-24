//! The entity and POI region files beside the terrain. orewyn runs neither, so they travel in the
//! chunk NBT under [`ENTITIES_KEY`] and [`POI_KEY`], end in `Chunk::opaque`, and go back to their
//! own files.

use crate::protocol::{Nbt, NbtCompound};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::poi::Point;

use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::poi::PoiChunk;
use crate::storage::anvil::world::{Regions, WorldFolder};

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

    /// Moves the entities and POI of an encoded chunk to their files, with `points` as the
    /// points of interest that its blocks are.
    pub(crate) fn split(
        &mut self,
        pos: ChunkPos,
        data_version: i32,
        chunk: &mut NbtCompound,
        points: &[Point],
        now: u32,
    ) -> Result<(), AnvilError> {
        if let Some(value) = chunk.remove(ENTITIES_KEY) {
            let mut entry = entry(data_version, "Entities", value);
            entry.insert("Position", Nbt::IntArray(vec![pos.x, pos.z]));
            write(&mut self.entities, pos, &entry, now)?;
        }
        let carried = chunk.remove(POI_KEY);
        let disk = self.poi.read_nbt(pos.x, pos.z)?;
        // An entry of another version is left alone: `join` did not give it to the chunk.
        let other = |nbt: &NbtCompound| nbt.get("DataVersion") != Some(&Nbt::Int(data_version));
        if disk.as_ref().is_some_and(other) {
            return Ok(());
        }
        let stored = match &carried {
            Some(value) => Some(entry(data_version, "Sections", value.clone())),
            // A point that this run made and removed is only on disk.
            None => disk,
        };
        let mut held = match &stored {
            Some(nbt) => match PoiChunk::decode(nbt, "poi") {
                Ok(held) if held.data_version == Some(data_version) => held,
                // What orewyn cannot read, or of another version, is kept as it is.
                _ => {
                    if carried.is_some() {
                        write(&mut self.poi, pos, nbt, now)?;
                    }
                    return Ok(());
                }
            },
            None => PoiChunk {
                data_version: Some(data_version),
                ..PoiChunk::default()
            },
        };
        if held.set_points(points) {
            write(&mut self.poi, pos, &held.encode(), now)?;
        } else if let (Some(nbt), true) = (&stored, carried.is_some()) {
            write(&mut self.poi, pos, nbt, now)?;
        }
        Ok(())
    }

    /// The points of interest of a chunk.
    pub(crate) fn points(
        &mut self,
        pos: ChunkPos,
        data_version: i32,
    ) -> Result<Vec<Point>, AnvilError> {
        let Some(nbt) = self.poi.read_nbt(pos.x, pos.z)? else {
            return Ok(Vec::new());
        };
        let points = PoiChunk::decode(&nbt, "poi")?;
        if points.data_version != Some(data_version) {
            return Ok(Vec::new());
        }
        Ok(points.points().collect())
    }
}

fn entry(data_version: i32, key: &str, value: Nbt) -> NbtCompound {
    NbtCompound::new()
        .with("DataVersion", Nbt::Int(data_version))
        .with(key, value)
}

fn write(
    regions: &mut Regions,
    pos: ChunkPos,
    entry: &NbtCompound,
    now: u32,
) -> Result<(), AnvilError> {
    let mut bytes = Vec::new();
    entry.encode_named("", &mut bytes);
    regions.write_chunk(pos.x, pos.z, &bytes, Compression::Zlib, now)
}
