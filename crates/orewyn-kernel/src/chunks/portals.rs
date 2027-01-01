//! What a portal needs of the chunks of a world: where it leads, and the height of a column.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::{ChunkPos, Dimension, HeightmapKind};

use super::world::WorldChunks;
use super::writes::square;
use crate::kernel::portals::Links;

/// The block of a lit portal.
pub(crate) const NETHER_PORTAL: &str = "minecraft:nether_portal";

impl WorldChunks {
    /// Where the portals of this world lead, which plugins hear of.
    pub(crate) const fn links(&self) -> &Links {
        &self.links
    }

    /// The extent of the dimension.
    pub(crate) const fn dimension(&self) -> Dimension {
        self.settings.dimension
    }

    /// Sets where the portals of this world lead.
    pub(crate) fn link(&mut self, links: Links) {
        self.links = links;
    }

    /// The name of the block at a position, or `None` where no full chunk is.
    pub(crate) fn block_name_at(&self, pos: Pos) -> Option<&str> {
        self.registry()?.block_name(self.state(pos)?)
    }

    /// Whether every chunk within `radius` chunks of `center` is at `full`.
    pub(crate) fn all_full(&self, center: ChunkPos, radius: i32) -> bool {
        square(center, radius).all(|p| self.full(p).is_some())
    }

    /// The y of the first free block above everything that stops motion (vanilla's
    /// `MOTION_BLOCKING` height).
    pub(crate) fn height(&self, x: i32, z: i32) -> Option<i32> {
        let chunk = self.full(ChunkPos::of_block(x, z))?;
        let at = |v: i32| usize::try_from(v & 15).ok();
        let height = chunk
            .heightmaps
            .get(HeightmapKind::MotionBlocking, at(x)?, at(z)?)?;
        Some(chunk.dimension.min_y + i32::from(height))
    }
}
