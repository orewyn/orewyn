//! What a portal needs of the chunks of a world: where it leads, and the height of a column.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::{ChunkPos, Dimension, HeightmapKind};

use super::world::WorldChunks;
use crate::kernel::portals::Links;

/// The block of a lit portal.
pub(crate) const NETHER_PORTAL: &str = "minecraft:nether_portal";

impl WorldChunks {
    /// Where the portals of this world lead.
    pub(crate) const fn links(&self) -> &Links {
        &self.links
    }

    /// The extent of the dimension.
    pub(crate) const fn dimension(&self) -> Dimension {
        self.settings.dimension
    }

    /// Whether a fire lights a portal frame.
    pub(crate) const fn lights_portals(&self) -> bool {
        self.settings.lights_portals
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
        let map = chunk.heightmaps.map(HeightmapKind::MotionBlocking)?;
        let column = usize::try_from((z & 15) * 16 + (x & 15)).ok()?;
        Some(chunk.dimension.min_y + i32::from(*map.get(column)?))
    }
}

fn square(center: ChunkPos, radius: i32) -> impl Iterator<Item = ChunkPos> {
    let side = move |c: i32| c.saturating_sub(radius)..=c.saturating_add(radius);
    side(center.z).flat_map(move |z| side(center.x).map(move |x| ChunkPos { x, z }))
}
