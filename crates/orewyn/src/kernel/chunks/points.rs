//! The points of interest around a position: those of the chunks in memory as their blocks
//! are, and those of the others from storage.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::poi::{PoiType, Point, points_in};
use orewyn_shared::world::provider::WorldStorage;
use orewyn_shared::world::{BlockRegistry, ChunkPos};

use super::world::WorldChunks;

/// A search of which the chunks in memory are done. [`Survey::finish`] reads the others, and
/// may run on another thread.
pub(crate) struct Survey {
    found: Vec<Point>,
    stored: Vec<ChunkPos>,
    storage: Option<Arc<dyn WorldStorage>>,
    registry: Arc<BlockRegistry>,
    world: String,
    wanted: Vec<&'static PoiType>,
    center: Pos,
    radius: i32,
}

impl WorldChunks {
    /// Looks for the points of the types `wanted` within `radius` blocks of `center` on x and
    /// z, at any height.
    pub(crate) fn survey(
        &self,
        center: Pos,
        radius: i32,
        wanted: Vec<&'static PoiType>,
    ) -> Option<Survey> {
        let registry = self.registry_arc()?;
        let [x, _, z] = center;
        let (low, high) = (
            ChunkPos::of_block(x.saturating_sub(radius), z.saturating_sub(radius)),
            ChunkPos::of_block(x.saturating_add(radius), z.saturating_add(radius)),
        );
        let mut found = Vec::new();
        let mut stored = Vec::new();
        for pos in (low.z..=high.z).flat_map(|z| (low.x..=high.x).map(move |x| ChunkPos { x, z })) {
            match self.entries.get(&pos).and_then(|e| e.chunk.as_ref()) {
                Some(chunk) => found.extend(points_in(chunk, &registry, |k| wanted.contains(&k))),
                None => stored.push(pos),
            }
        }
        Some(Survey {
            found,
            stored,
            storage: self.providers.storage.clone(),
            registry,
            world: self.ctx.world.clone(),
            wanted,
            center,
            radius,
        })
    }
}

impl Survey {
    /// Every point of the search.
    ///
    /// # Errors
    ///
    /// Returns the message of the storage if a chunk cannot be read.
    pub(crate) fn finish(self) -> Result<Vec<Point>, String> {
        let Self {
            mut found,
            stored,
            storage,
            registry,
            world,
            wanted,
            center: [x, _, z],
            radius,
        } = self;
        if let Some(storage) = storage.filter(|_| !stored.is_empty()) {
            if let Some(points) = storage.points_of_interest(&world, &stored) {
                found.extend(points?);
            } else {
                let loaded = storage.load(&world, &stored)?;
                let chunks = loaded.iter().flatten();
                found.extend(chunks.flat_map(|c| points_in(c, &registry, |_| true)));
            }
        }
        found.retain(|p| wanted.contains(&p.kind));
        found.retain(|p| p.pos[0].abs_diff(x) <= radius.unsigned_abs());
        found.retain(|p| p.pos[2].abs_diff(z) <= radius.unsigned_abs());
        Ok(found)
    }
}
