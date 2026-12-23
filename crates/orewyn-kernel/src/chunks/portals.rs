//! What a portal needs of the chunks of a world: where it leads, its portal blocks, and the
//! height of a column.

use orewyn_world::behaviour::{BlockView, Pos};
use orewyn_world::{ChunkPos, Dimension, HeightmapKind};

use super::world::WorldChunks;
use crate::portals::Links;

/// The block that the search looks for.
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

    /// The Nether portal blocks within `radius` blocks of a position on x and z, at any
    /// height: of the chunks in memory as they are, and of the others from storage.
    pub(crate) fn portal_blocks(&self, [x, _, z]: Pos, radius: i32) -> Vec<Pos> {
        let Some(registry) = self.registry() else {
            return Vec::new();
        };
        let is = |s: u32| registry.block_name(s) == Some(NETHER_PORTAL);
        let (low, high) = (
            ChunkPos::of_block(x.saturating_sub(radius), z.saturating_sub(radius)),
            ChunkPos::of_block(x.saturating_add(radius), z.saturating_add(radius)),
        );
        let mut found = Vec::new();
        let mut stored = Vec::new();
        for pos in (low.z..=high.z).flat_map(|z| (low.x..=high.x).map(move |x| ChunkPos { x, z })) {
            match self.entries.get(&pos).and_then(|e| e.chunk.as_ref()) {
                Some(chunk) => found.extend(chunk.find_blocks(is)),
                None => stored.push(pos),
            }
        }
        found.extend(self.stored_portals(&stored, is));
        found.retain(|p| p[0].abs_diff(x) <= radius.unsigned_abs());
        found.retain(|p| p[2].abs_diff(z) <= radius.unsigned_abs());
        found
    }

    fn stored_portals(&self, chunks: &[ChunkPos], is: impl Fn(u32) -> bool + Copy) -> Vec<Pos> {
        let Some(storage) = self.providers.storage.as_ref() else {
            return Vec::new();
        };
        if chunks.is_empty() {
            return Vec::new();
        }
        let world = &self.ctx.world;
        let found = storage.portals(world, chunks).unwrap_or_else(|| {
            let loaded = storage.load(world, chunks)?;
            Ok(loaded
                .iter()
                .flatten()
                .flat_map(|c| c.find_blocks(is))
                .collect())
        });
        found.unwrap_or_else(|why| {
            tracing::error!(%world, "stored portals were not read: {why}");
            Vec::new()
        })
    }
}

fn square(center: ChunkPos, radius: i32) -> impl Iterator<Item = ChunkPos> {
    let side = move |c: i32| c.saturating_sub(radius)..=c.saturating_add(radius);
    side(center.z).flat_map(move |z| side(center.x).map(move |x| ChunkPos { x, z }))
}
