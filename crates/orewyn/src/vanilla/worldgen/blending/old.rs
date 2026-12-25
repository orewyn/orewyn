//! The old chunks of one world, read from its storage as generation asks, each once.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use orewyn_shared::world::provider::{OldChunk, OldChunks};
use orewyn_shared::world::{BiomeRegistry, ChunkPos};

use super::data::{BlendingData, NewSides};
use super::ground::Ground;
use super::kept::Kept;

/// The most old chunks and blending data kept, about 100 MB. What was dropped is read again.
const KEPT: usize = 512;
/// The most positions remembered as new, a few MB.
const KEPT_NEW: usize = 1 << 17;

/// What is known about the chunk positions that generation asked about.
#[derive(Default)]
struct Known {
    /// Positions without an old chunk. A position never gains one.
    new: Kept<(), KEPT_NEW>,
    old: Kept<Arc<OldChunk>, KEPT>,
    /// `None` for an old chunk whose blending data cannot be made.
    data: Kept<Option<Arc<BlendingData>>, KEPT>,
}

/// The old chunks of a world.
pub struct OldTerrain {
    storage: Arc<dyn OldChunks>,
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
        storage: Arc<dyn OldChunks>,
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

    /// The old chunk at `(x, z)`, or `None` if that position is new. A chunk that cannot
    /// be read is logged and counts as new, so that it fails alone and not the terrain
    /// around it.
    #[must_use]
    pub fn chunk(&self, (x, z): (i32, i32)) -> Option<Arc<OldChunk>> {
        {
            let known = self.known();
            if known.new.get((x, z)).is_some() {
                return None;
            }
            if let Some(old) = known.old.get((x, z)) {
                return Some(old);
            }
        }
        let found = self.storage.old_chunk(&self.world, ChunkPos { x, z });
        let found = found.unwrap_or_else(|e| {
            self.not_blended((x, z), &e);
            None
        });
        let found = found.map(Arc::new);
        let mut known = self.known();
        match &found {
            Some(old) => known.old.insert((x, z), Arc::clone(old)),
            None => known.new.insert((x, z), ()),
        }
        found
    }

    /// Says that the chunks around the old one at `pos` are made as if it were not there.
    fn not_blended(&self, (x, z): (i32, i32), why: &dyn std::fmt::Display) {
        tracing::error!(
            minecraft.world.id = %self.world,
            minecraft.world.chunk.position = %format_args!("{x} {z}"),
            exception.message = %why,
            "an old chunk is not blended with the new ones"
        );
    }

    /// The blending data of the old chunk at `pos`, or `None` if that position is new.
    ///
    /// # Errors
    /// When the data of the server, not of the world, cannot be read.
    pub(super) fn data(&self, pos: (i32, i32)) -> Result<Option<Arc<BlendingData>>, String> {
        let kept = self.known().data.get(pos);
        if let Some(data) = kept {
            return Ok(data);
        }
        let Some(old) = self.chunk(pos) else {
            return Ok(None);
        };
        let mut sides = NewSides::default();
        for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            if (dx, dz) != (0, 0) && self.chunk((pos.0 + dx, pos.1 + dz)).is_none() {
                sides.0.insert((dx, dz));
            }
        }
        let ground = self
            .ground
            .get_or_init(|| Ground::load(&self.vanilla_dir))
            .as_ref()
            .map_err(Clone::clone)?;
        let data = BlendingData::new(&old, &sides, ground, &self.biomes)
            .inspect_err(|e| self.not_blended(pos, e))
            .ok()
            .map(Arc::new);
        if let Some(data) = &data
            && old.heights.as_deref() != Some(data.saved_heights())
        {
            let at = ChunkPos { x: pos.0, z: pos.1 };
            self.storage
                .keep_blending_heights(&self.world, at, data.saved_heights());
        }
        self.known().data.insert(pos, data.clone());
        Ok(data)
    }
}
