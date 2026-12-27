//! The heightmaps of the chunks that the client holds.

use orewyn_shared::world::{ChunkPos, HeightmapKind};

use crate::tools::testclient::TestClient;

impl TestClient {
    /// The y of the first free block of a column by a heightmap, if the chunk is loaded and
    /// came with that map.
    #[must_use]
    pub fn height_at(&self, kind: HeightmapKind, x: i32, z: i32) -> Option<i32> {
        let chunk = self.view.chunks.get(&ChunkPos::of_block(x, z))?;
        let column = |v: i32| usize::try_from(v & 15).ok();
        let height = chunk.heightmaps.get(kind, column(x)?, column(z)?)?;
        Some(i32::from(height) + chunk.dimension.min_y)
    }
}
