//! The loaded chunks as the spawn cycle reads them.

use std::sync::Arc;

use orewyn_shared::world::spawning::{SpawnView, StructureBounds};
use orewyn_shared::world::{ChunkPos, HeightmapKind};

use super::world::WorldChunks;

impl SpawnView for WorldChunks {
    fn top(&self, x: i32, z: i32) -> Option<i32> {
        self.surface(x, z, HeightmapKind::WorldSurface)
    }

    fn surface(&self, x: i32, z: i32, kind: HeightmapKind) -> Option<i32> {
        let chunk = self.full(ChunkPos::of_block(x, z))?;
        let at = |v: i32| usize::try_from(v & 15).ok();
        let height = chunk.heightmaps.get(kind, at(x)?, at(z)?)?;
        Some(i32::from(height) + self.settings.dimension.min_y)
    }

    fn min_y(&self) -> i32 {
        self.settings.dimension.min_y
    }

    fn max_y(&self) -> i32 {
        let d = self.settings.dimension;
        d.min_y.saturating_add(d.height).saturating_sub(1)
    }

    fn thundering(&self) -> bool {
        self.thunders()
    }

    fn structures_at(&self, chunk: ChunkPos) -> Vec<Arc<StructureBounds>> {
        self.starts_at(chunk)
    }
}
