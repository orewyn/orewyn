//! What an export of a world reads: its stored chunks with the loaded ones laid over them,
//! as a read-only storage that an [`Exporter`] converts from
//! ([ADR-0230](../../../../docs/adr/ADR-0230-exporting-and-writing-worlds.md)).

use crate::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::provider::OldChunks;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::Preset;
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Status};

use super::packed::Held;
use super::world::WorldChunks;

/// The format of an export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    /// A vanilla world folder.
    Anvil,
    /// One Polar file.
    Polar,
    /// One Slime file.
    Slime,
    /// A Sponge schematic of a box.
    Schem,
}

impl ExportFormat {
    /// The format that a plugin names.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "anvil" => Some(Self::Anvil),
            "polar" => Some(Self::Polar),
            "slime" => Some(Self::Slime),
            "schem" => Some(Self::Schem),
            _ => None,
        }
    }
}

/// A box of blocks, both corners included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    /// The corner with the lowest coordinates.
    pub min: [i32; 3],
    /// The corner with the highest coordinates.
    pub max: [i32; 3],
}

impl Region {
    /// The box between two corners, in any order.
    #[must_use]
    pub fn new(a: [i32; 3], b: [i32; 3]) -> Self {
        Self {
            min: std::array::from_fn(|i| a[i].min(b[i])),
            max: std::array::from_fn(|i| a[i].max(b[i])),
        }
    }

    /// Whether the box has a block in the chunk.
    #[must_use]
    pub const fn touches(&self, chunk: ChunkPos) -> bool {
        chunk.x >= self.min[0] >> 4
            && chunk.x <= self.max[0] >> 4
            && chunk.z >= self.min[2] >> 4
            && chunk.z <= self.max[2] >> 4
    }
}

/// One export, ready to be written beside the tick.
pub struct ExportJob {
    /// The chunks to write. It lists and loads them, and refuses every write.
    pub source: Arc<dyn WorldStorage>,
    /// The format.
    pub format: ExportFormat,
    /// The file or folder to write, which holds nothing yet.
    pub path: String,
    /// The box to write; `None` for the whole world.
    pub region: Option<Region>,
    /// The dimension of the world.
    pub dimension: DimensionType,
    /// The seed of the world.
    pub seed: i64,
    /// The overworld preset of the world.
    pub preset: Preset,
    /// The spawn point of the world.
    pub spawn: (i32, i32, i32),
    /// The yaw and pitch at that point.
    pub spawn_rotation: [f32; 2],
}

/// Writes exports. The server implements it with its storage providers.
pub trait Exporter: Send + Sync {
    /// Writes one export. It runs on a thread of its own.
    ///
    /// # Errors
    ///
    /// Returns why the export was not written.
    fn export(&self, job: &ExportJob) -> Result<(), String>;
}

/// The chunks of one export.
struct Source {
    /// The storage of the world and the name it knows the world by; `None` when every chunk
    /// is in `loaded`.
    stored: Option<(Arc<dyn WorldStorage>, String)>,
    /// The chunks as memory had them, which win over the stored ones.
    loaded: BTreeMap<ChunkPos, Arc<Chunk>>,
    /// The held chunks, which win over the stored ones too.
    held: Held,
    region: Option<Region>,
}

fn refused<T>() -> Result<T, String> {
    Err("an export source is read only".into())
}

impl OldChunks for Source {}

impl WorldStorage for Source {
    fn open(&self, _: &str, _: &str, _: &DimensionType) -> Result<WorldMeta, String> {
        refused()
    }

    fn load(&self, _: &str, chunks: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        let missing: Vec<ChunkPos> = chunks
            .iter()
            .filter(|p| !self.loaded.contains_key(p) && !self.held.contains_key(*p))
            .copied()
            .collect();
        let mut stored = match &self.stored {
            Some((storage, world)) => storage.load(world, &missing)?,
            None => vec![None; missing.len()],
        }
        .into_iter();
        chunks
            .iter()
            .map(|p| match (self.loaded.get(p), self.held.get(p)) {
                (Some(chunk), _) => Ok(Some((**chunk).clone())),
                (None, Some(held)) => held.unpack().map(Some),
                (None, None) => Ok(stored.next().flatten()),
            })
            .collect()
    }

    fn save(&self, _: &str, _: &[Chunk]) -> Result<(), String> {
        refused()
    }

    fn chunks(&self, _: &str) -> Result<Vec<ChunkPos>, String> {
        let mut all: BTreeSet<ChunkPos> = self.loaded.keys().copied().collect();
        all.extend(self.held.keys());
        if let Some((storage, world)) = &self.stored {
            all.extend(storage.chunks(world)?);
        }
        if let Some(region) = self.region {
            all.retain(|p| region.touches(*p));
        }
        Ok(all.into_iter().collect())
    }

    fn close(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

impl WorldChunks {
    /// What an export of this world reads, as the chunks are now.
    ///
    /// # Errors
    ///
    /// A template chunk of a copy that cannot be read.
    // ponytail: the loaded chunks are copied on the tick thread, as a save does. Upgrade path:
    // share them and write the scheduled ticks in on the export thread.
    pub(crate) fn export_source(
        &self,
        region: Option<Region>,
    ) -> Result<Arc<dyn WorldStorage>, String> {
        let wanted = |p: &ChunkPos| region.is_none_or(|r| r.touches(*p));
        let copy = self.template().is_some();
        let (stored, chunks) = if copy {
            (None, self.unheld_snapshot()?)
        } else {
            let storage = self.providers.storage.clone();
            let loaded = self.entries.values().filter_map(|e| e.chunk.clone());
            (
                storage.map(|s| (s, self.ctx.world.clone())),
                loaded.filter(|c| c.status != Status::Empty).collect(),
            )
        };
        let loaded = chunks
            .into_iter()
            .filter(|c| wanted(&c.pos))
            .map(|c| (c.pos, Arc::new(self.to_save(c.pos, &c))))
            .collect();
        // A copy has what a template saved from it would have: the `full` chunks.
        let least = if copy { Status::Full } else { Status::Biomes };
        let held = self.away.held.iter();
        let held = held.filter(|(_, c)| c.status() >= least);
        let held = held.map(|(p, c)| (*p, Arc::clone(c))).collect();
        Ok(Arc::new(Source {
            stored,
            loaded,
            held,
            region,
        }))
    }

    /// The dimension of the world, as storage opens it.
    pub(crate) fn storage_dimension(&self) -> DimensionType {
        let extent = self.settings.dimension;
        DimensionType {
            id: self.settings.dimension_type.clone(),
            extent,
            logical_height: extent.height,
            has_ceiling: false,
            ambient_light: 0.0,
        }
    }

    /// Whether changes of this world ever reach storage.
    pub(crate) fn writes_storage(&self) -> bool {
        self.providers.storage.is_some() && !self.never_saves()
    }
}
