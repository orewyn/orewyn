//! The old chunks of one world, read from its storage as generation asks, each once.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use orewyn_shared::world::provider::{OldChunk, WorldStorage};
use orewyn_shared::world::{BiomeRegistry, ChunkPos};

use super::data::{BlendingData, NewSides};
use super::ground::Ground;

/// The most old chunks and blending data kept, about 100 MB. What was dropped is read again.
const KEPT: usize = 512;

/// What is known about the chunk positions that generation asked about.
#[derive(Default)]
struct Known {
    /// Positions without an old chunk. A position never gains one.
    new: std::collections::BTreeSet<(i32, i32)>,
    old: BTreeMap<(i32, i32), Arc<OldChunk>>,
    data: BTreeMap<(i32, i32), Arc<BlendingData>>,
}

/// The old chunks of a world.
pub struct OldTerrain {
    storage: Arc<dyn WorldStorage>,
    world: String,
    vanilla_dir: PathBuf,
    pub(crate) biomes: BiomeRegistry,
    ground: OnceLock<Result<Ground, String>>,
    known: Mutex<Known>,
}

impl OldTerrain {
    /// The old chunks of `world` in `storage`, over the data in `vanilla_dir`.
    #[must_use]
    pub fn new(
        storage: Arc<dyn WorldStorage>,
        world: String,
        vanilla_dir: &Path,
        biomes: BiomeRegistry,
    ) -> Self {
        Self {
            storage,
            world,
            vanilla_dir: vanilla_dir.to_owned(),
            biomes,
            ground: OnceLock::new(),
            known: Mutex::default(),
        }
    }

    /// The ID of the world.
    #[must_use]
    pub fn world(&self) -> &str {
        &self.world
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        // What a panic left is still what storage holds.
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The old chunk at `(x, z)`, or `None` if that position is new.
    ///
    /// # Errors
    /// When storage cannot read the chunk.
    pub fn chunk(&self, (x, z): (i32, i32)) -> Result<Option<Arc<OldChunk>>, String> {
        {
            let known = self.known();
            if known.new.contains(&(x, z)) {
                return Ok(None);
            }
            if let Some(old) = known.old.get(&(x, z)) {
                return Ok(Some(Arc::clone(old)));
            }
        }
        let found = self
            .storage
            .old_chunk(&self.world, ChunkPos { x, z })
            .map_err(|e| format!("blending chunk {x} {z}: {e}"))?
            .map(Arc::new);
        let mut known = self.known();
        match &found {
            Some(old) => {
                // ponytail: cleared when full. Upgrade path: least recently used eviction.
                if known.old.len() >= KEPT {
                    known.old.clear();
                }
                known.old.insert((x, z), Arc::clone(old));
            }
            None => {
                known.new.insert((x, z));
            }
        }
        Ok(found)
    }

    /// The blending data of the old chunk at `pos`, or `None` if that position is new.
    pub(super) fn data(&self, pos: (i32, i32)) -> Result<Option<Arc<BlendingData>>, String> {
        if let Some(data) = self.known().data.get(&pos) {
            return Ok(Some(Arc::clone(data)));
        }
        let Some(old) = self.chunk(pos)? else {
            return Ok(None);
        };
        let mut sides = NewSides::default();
        for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            if (dx, dz) != (0, 0) && self.chunk((pos.0 + dx, pos.1 + dz))?.is_none() {
                sides.0.insert((dx, dz));
            }
        }
        let ground = self
            .ground
            .get_or_init(|| Ground::load(&self.vanilla_dir))
            .as_ref()
            .map_err(Clone::clone)?;
        let data = Arc::new(BlendingData::new(&old, &sides, ground, &self.biomes)?);
        let mut known = self.known();
        if known.data.len() >= KEPT {
            known.data.clear();
        }
        known.data.insert(pos, Arc::clone(&data));
        Ok(Some(data))
    }
}
