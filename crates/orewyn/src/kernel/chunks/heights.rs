//! The heightmaps that a change of one block keeps up to date.

use orewyn_shared::world::behaviour::{Pos, Traits};
use orewyn_shared::world::{Chunk, HeightmapKind};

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
