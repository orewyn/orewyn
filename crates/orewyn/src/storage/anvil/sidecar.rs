//! The entity and POI region files beside the terrain. They travel in the
//! chunk NBT under [`ENTITIES_KEY`] and [`POI_KEY`]: what the chunk model does not take up ends
//! in `Chunk::opaque`, and all of it goes back to these
//! files.

use std::path::Path;

use crate::storage::anvil::convert::{bad, write_opaque};
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::poi::Point;
use orewyn_shared::world::provider::{UPGRADE_ENTITIES, UPGRADE_OLDEST};

use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::poi::PoiChunk;
use crate::storage::anvil::upgrade::{self, Backup, Upgrade};
use crate::storage::anvil::world::{Regions, WorldFolder};

pub use orewyn_shared::world::provider::ENTITIES_KEY;
/// The key of a chunk's points of interest: the `Sections` compound of a POI chunk.
pub const POI_KEY: &str = "orewyn:poi";

/// Adds `entities`, each a compound of network NBT, to the entity list in the opaque part of
/// a chunk.
///
/// # Errors
/// When the opaque part or an entity is not NBT, or the entity list holds other things.
pub fn add_entities(opaque: &mut Vec<u8>, entities: &[Vec<u8>]) -> Result<(), AnvilError> {
    if entities.is_empty() {
        return Ok(());
    }
    let mut out = NbtCompound::new();
    write_opaque(opaque, &mut out, "a new chunk")?;
    let mut items = match out.get(ENTITIES_KEY) {
        Some(Nbt::List(list)) => list.items().to_vec(),
        _ => Vec::new(),
    };
    for entity in entities {
        let read = NbtCompound::decode_stored(&mut entity.as_slice())
            .map_err(|e| bad("a new chunk", e.to_string()))?;
        items.push(Nbt::Compound(read));
    }
    let list = NbtList::new(items).map_err(|e| bad("a new chunk", e.to_string()))?;
    out.insert(ENTITIES_KEY, Nbt::List(list));
    *opaque = encode_to_vec(&out);
    Ok(())
}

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

    /// Adds the entities and POI of the chunk to its NBT. Older entities are upgraded with
    /// `upgrade`, after their region file went to the backup, as vanilla does when it loads
    /// them. An entry that is still of another `DataVersion` is left alone on disk.
    pub(crate) fn join(
        &mut self,
        pos: ChunkPos,
        data_version: i32,
        chunk: &mut NbtCompound,
        upgrade: Option<(&Upgrade, &Path)>,
    ) -> Result<(), AnvilError> {
        if let Some(mut entry) = self.entities.read_nbt(pos.x, pos.z)? {
            // What is older than 1.18 has no steps and stays as it is.
            let older = upgrade::data_version(&entry)
                .filter(|v| (UPGRADE_OLDEST..data_version).contains(v));
            if let (Some(from), Some((upgrade, world))) = (older, upgrade) {
                Backup::new(world, from).keep(&self.entities.file_path(pos.x, pos.z))?;
                let what = format!("entity chunk ({}, {})", pos.x, pos.z);
                entry = upgrade.apply(&what, UPGRADE_ENTITIES, from, &entry)?;
            }
            take(&mut entry, data_version, "Entities", ENTITIES_KEY, chunk);
        }
        if let Some(mut entry) = self.poi.read_nbt(pos.x, pos.z)? {
            take(&mut entry, data_version, "Sections", POI_KEY, chunk);
        }
        Ok(())
    }

    /// Moves the entities and POI of an encoded chunk to their files, with `points` as the
    /// points of interest that its blocks are. An entry that would not change is not written,
    /// so its bytes stay as they are.
    pub(crate) fn split(
        &mut self,
        pos: ChunkPos,
        data_version: i32,
        chunk: &mut NbtCompound,
        points: &[Point],
        now: u32,
    ) -> Result<(), AnvilError> {
        if let Some(value) = chunk.remove(ENTITIES_KEY) {
            self.split_entities(pos, data_version, value, now)?;
        }
        let carried = chunk.remove(POI_KEY);
        let disk = self.poi.read_nbt(pos.x, pos.z)?;
        // An entry of another version is left alone: `join` did not give it to the chunk.
        if disk.as_ref().is_some_and(|nbt| is_other(nbt, data_version)) {
            return Ok(());
        }
        let stored = match carried {
            Some(value) => Some(entry(disk.as_ref(), data_version, "Sections", value)),
            // A point that this run made and removed is only on disk.
            None => disk.clone(),
        };
        let mut held = match &stored {
            Some(nbt) => match PoiChunk::decode(nbt, "poi") {
                Ok(held) if held.data_version == Some(data_version) => held,
                // What orewyn cannot read, or of another version, is kept as it is.
                _ => return write_changed(&mut self.poi, pos, disk.as_ref(), nbt, now),
            },
            None => PoiChunk {
                data_version: Some(data_version),
                ..PoiChunk::default()
            },
        };
        let new = if held.set_points(points) {
            Some(held.encode())
        } else {
            stored
        };
        match new {
            Some(new) => write_changed(&mut self.poi, pos, disk.as_ref(), &new, now),
            None => Ok(()),
        }
    }

    /// Stores the entity list of a chunk. A chunk with none is removed, as vanilla does. An
    /// entry of a version that `join` cannot give to the chunk is left alone.
    fn split_entities(
        &mut self,
        pos: ChunkPos,
        data_version: i32,
        value: Nbt,
        now: u32,
    ) -> Result<(), AnvilError> {
        let disk = self.entities.read_nbt(pos.x, pos.z)?;
        // ponytail: a block that falls through such a chunk, or an entity placed in it, is not
        // saved there. Upgrade path:
        // steps for the entity data before 1.18.
        // An older entry that has steps was upgraded into the chunk, so it is replaced.
        let joined = |nbt: &NbtCompound| {
            upgrade::data_version(nbt).is_some_and(|v| (UPGRADE_OLDEST..=data_version).contains(&v))
        };
        if disk.as_ref().is_some_and(|nbt| !joined(nbt)) {
            return Ok(());
        }
        if matches!(&value, Nbt::List(list) if list.items().is_empty()) {
            return self.entities.delete_chunk(pos.x, pos.z);
        }
        let mut new = entry(disk.as_ref(), data_version, "Entities", value);
        new.insert("Position", Nbt::IntArray(vec![pos.x, pos.z]));
        write_changed(&mut self.entities, pos, disk.as_ref(), &new, now)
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

fn is_other(entry: &NbtCompound, data_version: i32) -> bool {
    upgrade::data_version(entry) != Some(data_version)
}

/// Moves the `from` of an entry of the current version into the chunk, as `to`.
fn take(entry: &mut NbtCompound, data_version: i32, from: &str, to: &str, chunk: &mut NbtCompound) {
    if upgrade::data_version(entry) == Some(data_version)
        && let Some(value) = entry.remove(from)
    {
        chunk.insert(to, value);
    }
}

/// `disk` with `value` at `key`, so that what else it holds stays where it is.
fn entry(disk: Option<&NbtCompound>, data_version: i32, key: &str, value: Nbt) -> NbtCompound {
    let mut out = disk.cloned().unwrap_or_default();
    out.insert("DataVersion", Nbt::Int(data_version));
    out.insert(key, value);
    out
}

fn write_changed(
    regions: &mut Regions,
    pos: ChunkPos,
    disk: Option<&NbtCompound>,
    new: &NbtCompound,
    now: u32,
) -> Result<(), AnvilError> {
    if disk == Some(new) {
        return Ok(());
    }
    let mut bytes = Vec::new();
    new.encode_named("", &mut bytes);
    regions.write_chunk(pos.x, pos.z, &bytes, Compression::Zlib, now)
}
