//! The entity and POI region files beside the terrain. They travel in the
//! chunk NBT under [`ENTITIES_KEY`] and [`POI_KEY`]: what the chunk model does not take up ends
//! in `Chunk::opaque`, and all of it goes back to these
//! files.

use std::path::Path;

use crate::model::world_upgrade::{UPGRADE_ENTITIES, UPGRADE_OLDEST};
use crate::wire::{Nbt, NbtCompound};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::poi::Point;

use crate::compression::Compression;
use crate::error::AnvilError;
use crate::poi::PoiChunk;
use crate::upgrade::{self, Backup, Upgrade};
use crate::world::{Regions, Staged, WorldFolder};

pub use orewyn_shared::world::provider::ENTITIES_KEY;
/// The key of a chunk's points of interest: the `Sections` compound of a POI chunk.
pub const POI_KEY: &str = "orewyn:poi";

/// The entries of a save that wait for [`Pending::commit`].
#[derive(Default)]
pub(crate) struct Pending {
    entities: Staged,
    poi: Staged,
}

impl Pending {
    /// Makes the entries visible, with two syncs for each region file.
    pub(crate) fn commit(self) -> Result<(), AnvilError> {
        self.entities.commit()?;
        self.poi.commit()
    }
}

/// The entity and POI regions of one dimension.
///
/// An entry is read, changed and written with its file free in between, so two threads must
/// not save the same chunk at once. The kernel never does.
pub(crate) struct Sidecars {
    entities: Regions,
    poi: Regions,
}

impl Sidecars {
    pub(crate) fn open(
        folder: &WorldFolder,
        dimension: &str,
        read_only: bool,
        compression: Compression,
    ) -> Result<Self, AnvilError> {
        let part = |name| {
            if read_only {
                folder.part_read_only(dimension, name)
            } else {
                folder.part(dimension, name)
            }
        };
        Ok(Self {
            entities: part("entities")?.with_compression(compression),
            poi: part("poi")?.with_compression(compression),
        })
    }

    /// Adds the entities and POI of the chunk to its NBT. Older entities are upgraded with
    /// `upgrade`, after their region file went to the backup, as vanilla does when it loads
    /// them. An entry that is still of another `DataVersion` is left alone on disk.
    pub(crate) fn join(
        &self,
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
                self.entities
                    .keep(pos.x, pos.z, &Backup::new(world, from))?;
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
        &self,
        pos: ChunkPos,
        data_version: i32,
        chunk: &mut NbtCompound,
        points: &[Point],
        now: u32,
        pending: &mut Pending,
    ) -> Result<(), AnvilError> {
        if let Some(value) = chunk.remove(ENTITIES_KEY) {
            self.split_entities(pos, data_version, value, now, &mut pending.entities)?;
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
                // What Orewyn cannot read, or of another version, is kept as it is.
                _ => {
                    return stage_changed(
                        &self.poi,
                        pos,
                        disk.as_ref(),
                        nbt,
                        now,
                        &mut pending.poi,
                    );
                }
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
            Some(new) => stage_changed(&self.poi, pos, disk.as_ref(), &new, now, &mut pending.poi),
            None => Ok(()),
        }
    }

    /// Stores the entity list of a chunk. A chunk with none is removed, as vanilla does. An
    /// entry of a version that `join` cannot give to the chunk is left alone.
    fn split_entities(
        &self,
        pos: ChunkPos,
        data_version: i32,
        value: Nbt,
        now: u32,
        staged: &mut Staged,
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
            return self.entities.stage_delete(pos.x, pos.z, staged);
        }
        let mut new = entry(disk.as_ref(), data_version, "Entities", value);
        new.insert("Position", Nbt::IntArray(vec![pos.x, pos.z]));
        stage_changed(&self.entities, pos, disk.as_ref(), &new, now, staged)
    }

    /// The points of interest of a chunk.
    pub(crate) fn points(
        &self,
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

fn stage_changed(
    regions: &Regions,
    pos: ChunkPos,
    disk: Option<&NbtCompound>,
    new: &NbtCompound,
    now: u32,
    staged: &mut Staged,
) -> Result<(), AnvilError> {
    if disk == Some(new) {
        return Ok(());
    }
    let (mut bytes, mut packed) = (Vec::new(), Vec::new());
    new.encode_named("", &mut bytes);
    let compression = regions.compression();
    regions.pack(&bytes, compression, &mut packed);
    regions.stage_packed(&[(pos.x, pos.z, &packed)], compression, now, staged)
}
