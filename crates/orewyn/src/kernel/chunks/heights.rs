//! The heightmaps of the full chunks: made where a chunk has none, and kept up to date by each
//! change of a block.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{Pos, Traits};
use orewyn_shared::world::{Chunk, HeightmapKind, PaletteKind, Status};

use super::world::WorldChunks;

/// The heightmaps that the client reads.
pub(super) const MAPS: [HeightmapKind; 4] = [
    HeightmapKind::WorldSurface,
    HeightmapKind::OceanFloor,
    HeightmapKind::MotionBlocking,
    HeightmapKind::MotionBlockingNoLeaves,
];

impl WorldChunks {
    /// Gives a full chunk the maps that it lacks, from its blocks: a void world, or a storage
    /// that kept none, gives a chunk without them.
    // ponytail: a template chunk without maps is copied by each world that loads it. Upgrade
    // path: make the maps once, in the cache of the template.
    pub(super) fn with_heights(&self, mut chunk: Arc<Chunk>) -> Arc<Chunk> {
        let Some(registry) = self.registry() else {
            return chunk;
        };
        let missing: Vec<HeightmapKind> = MAPS
            .into_iter()
            .filter(|k| chunk.heightmaps.map(*k).is_none())
            .collect();
        if chunk.status != Status::Full || missing.is_empty() {
            return chunk;
        }
        let mut maps: Vec<_> = missing.into_iter().map(|k| (k, [0_u16; 256])).collect();
        for (i, section) in chunk.sections.iter().enumerate().rev() {
            let blocks = &section.blocks;
            if blocks.kind() == PaletteKind::Single && registry.is_air(blocks.get(0)) {
                continue;
            }
            // From the top down, so that the first block that counts in a column stays.
            for index in (0..4096).rev() {
                let state = blocks.get(index);
                if !registry.is_air(state) {
                    let height = u16::try_from(i * 16 + index / 256 + 1).unwrap_or(0);
                    mark(&mut maps, index % 256, height, self.traits(state));
                }
            }
        }
        for (kind, map) in maps {
            Arc::make_mut(&mut chunk).heightmaps.set_map(kind, map);
        }
        chunk
    }
}

/// Writes the height of a block that is not air into each map that counts it and has nothing in
/// its column yet.
fn mark(
    maps: &mut [(HeightmapKind, [u16; 256])],
    column: usize,
    height: u16,
    traits: Option<Traits>,
) {
    for (kind, map) in maps {
        if let Some(value) = map.get_mut(column)
            && *value == 0
            && counts(*kind, false, traits)
        {
            *value = height;
        }
    }
}

/// Whether a block of a state counts for the heightmap.
pub(super) fn counts(kind: HeightmapKind, air: bool, t: Option<Traits>) -> bool {
    let t = t.map_or((false, false, false), |t| {
        (t.blocks_motion, t.fluid, t.leaves)
    });
    let (motion, fluid, leaves) = t;
    match kind {
        HeightmapKind::OceanFloor => motion,
        HeightmapKind::MotionBlocking => motion || fluid,
        HeightmapKind::MotionBlockingNoLeaves => (motion || fluid) && !leaves,
        _ => !air,
    }
}

/// A heightmap value is the height above the bottom of the first free block.
pub(super) fn update_heights(
    chunk: &mut Chunk,
    [x, y, z]: Pos,
    kinds: &[(HeightmapKind, bool)],
    below: &[(HeightmapKind, Option<i32>)],
) {
    let min = chunk.dimension.min_y;
    let (Ok(cx), Ok(cz)) = (usize::try_from(x & 15), usize::try_from(z & 15)) else {
        return;
    };
    for (kind, matches) in kinds {
        let Some(mut map) = chunk.heightmaps.map(*kind).copied() else {
            continue;
        };
        let at = cz * 16 + cx;
        let Some(value) = map.get_mut(at) else {
            continue;
        };
        let here = u16::try_from(y - min + 1).unwrap_or(0);
        if *matches {
            *value = (*value).max(here);
        } else if *value == here {
            let top = below.iter().find(|(k, _)| k == kind).and_then(|(_, t)| *t);
            *value = top.map_or(0, |t| u16::try_from(t - min + 1).unwrap_or(0));
        }
        chunk.heightmaps.set_map(*kind, map);
    }
}
