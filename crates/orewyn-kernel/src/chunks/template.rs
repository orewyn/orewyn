//! A template: a stored world that temporary worlds are copies of. It is opened read-only and
//! its chunks are shared, never changed
//! ([ADR-0169](../../../../docs/adr/ADR-0169-copy-on-write-chunks.md)).

use crate::model::world_storage::WorldStorage;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use orewyn_shared::world::{Chunk, ChunkPos, DimensionType, Preset, SectionLight, Status};

use super::jobs::default_light;

/// Chunks that one storage call preloads.
const PRELOAD_BATCH: usize = 16;

/// The chunks of a template, by position; `None` for a stored chunk that is not part of it.
type Cache = BTreeMap<ChunkPos, Option<Arc<Chunk>>>;

/// A read-only world that copies share.
pub struct Template {
    id: String,
    /// The name that storage knows the open template by; it cannot collide with a world ID.
    key: String,
    storage: Arc<dyn WorldStorage>,
    positions: BTreeSet<ChunkPos>,
    dimension: DimensionType,
    cache: RwLock<Cache>,
    /// The seed that storage kept.
    pub seed: Option<i64>,
    /// The spawn point that storage kept.
    pub spawn: Option<(i32, i32, i32)>,
    /// The yaw and pitch at that point.
    pub spawn_rotation: [f32; 2],
    /// The overworld preset that storage kept.
    pub preset: Preset,
}

/// The name under which a template is open in its storage.
#[must_use]
pub fn storage_key(id: &str) -> String {
    format!("template/{id}")
}

impl Template {
    /// Opens the stored world at `path` read-only.
    ///
    /// # Errors
    ///
    /// The storage cannot open it read-only, or it has more than `max_chunks` chunks.
    pub fn open(
        id: &str,
        storage: Arc<dyn WorldStorage>,
        path: &str,
        dimension: &DimensionType,
        max_chunks: usize,
    ) -> Result<Self, String> {
        let key = storage_key(id);
        let failed = |e: String| format!("template `{id}` did not open: {e}");
        let meta = storage
            .open_read_only(&key, path, dimension)
            .map_err(failed)?;
        let positions: BTreeSet<ChunkPos> =
            storage.chunks(&key).map_err(failed)?.into_iter().collect();
        if positions.len() > max_chunks {
            return Err(format!(
                "template `{id}` has {} chunks, over the limit of {max_chunks} \
                 (`templates.max-chunks`)",
                positions.len()
            ));
        }
        let preset = storage.preset(&key).map_err(failed)?.unwrap_or_default();
        Ok(Self {
            preset,
            id: id.to_owned(),
            key,
            storage,
            positions,
            dimension: dimension.clone(),
            cache: RwLock::default(),
            seed: meta.seed,
            spawn: meta.spawn,
            spawn_rotation: meta.spawn_rotation,
        })
    }

    /// The template ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The storage that reads the template, which also writes copies saved from it.
    #[must_use]
    pub fn storage(&self) -> &Arc<dyn WorldStorage> {
        &self.storage
    }

    /// The dimension that the template was opened for.
    #[must_use]
    pub fn dimension(&self) -> &DimensionType {
        &self.dimension
    }

    /// The positions that the template stores.
    #[must_use]
    pub fn positions(&self) -> &BTreeSet<ChunkPos> {
        &self.positions
    }

    /// Whether the template stores a chunk at `pos`.
    #[must_use]
    pub fn contains(&self, pos: ChunkPos) -> bool {
        self.positions.contains(&pos)
    }

    /// Loads every chunk now.
    ///
    /// # Errors
    ///
    /// A chunk that cannot be read.
    pub fn preload(&self) -> Result<(), String> {
        let all: Vec<ChunkPos> = self.positions.iter().copied().collect();
        for batch in all.chunks(PRELOAD_BATCH) {
            self.chunks(batch)?;
        }
        Ok(())
    }

    /// The shared chunks at these positions, loaded on first use. `None` for a position that is
    /// not in the template; a stored chunk that is not at `full` counts as not in it.
    ///
    /// # Errors
    ///
    /// A chunk that cannot be read.
    pub fn chunks(&self, at: &[ChunkPos]) -> Result<Vec<Option<Arc<Chunk>>>, String> {
        let missing: Vec<ChunkPos> = {
            let cache = self.cache.read().map_err(|_| self.broken())?;
            at.iter()
                .filter(|p| self.contains(**p) && !cache.contains_key(p))
                .copied()
                .collect()
        };
        if !missing.is_empty() {
            let loaded = self.storage.load_shared(&self.key, &missing)?;
            let mut cache = self.cache.write().map_err(|_| self.broken())?;
            for (pos, chunk) in missing.into_iter().zip(loaded) {
                cache.entry(pos).or_insert_with(|| chunk.and_then(shared));
            }
        }
        let cache = self.cache.read().map_err(|_| self.broken())?;
        Ok(at.iter().map(|p| cache.get(p).cloned().flatten()).collect())
    }

    fn broken(&self) -> String {
        format!("template `{}` is unavailable", self.id)
    }
}

impl Drop for Template {
    fn drop(&mut self) {
        let _ = self.storage.close(&self.key);
    }
}

fn shared(mut chunk: Arc<Chunk>) -> Option<Arc<Chunk>> {
    if chunk.status != Status::Full {
        return None;
    }
    let unlit = |l: &[SectionLight]| l.iter().all(|s| matches!(s, SectionLight::Unlit));
    if unlit(&chunk.light.sky) && unlit(&chunk.light.block) {
        Arc::make_mut(&mut chunk).light = default_light(chunk.dimension).into();
    }
    Some(chunk)
}
