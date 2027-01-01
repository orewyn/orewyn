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
            .filter(|k| chunk.heightmaps.get(*k, 0, 0).is_none())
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

/// Keeps the maps of `chunk` after a change of the block at `pos`. A heightmap value is the
/// height above the bottom of the first free block. `of` says of a state whether it is air, and
/// its traits. The column is scanned only when this block was its top for a kind and no longer
/// counts for it.
pub(super) fn update_heights(
    chunk: &mut Chunk,
    [x, y, z]: Pos,
    of: impl Fn(u32) -> (bool, Option<Traits>),
) {
    let min = chunk.dimension.min_y;
    let (Ok(cx), Ok(cz)) = (usize::try_from(x & 15), usize::try_from(z & 15)) else {
        return;
    };
    let Some(state) = chunk.block(x, y, z) else {
        return;
    };
    let here = u16::try_from(y - min + 1).unwrap_or(0);
    let (air, traits) = of(state);
    let mut lost = [None; MAPS.len()];
    for (kind, lost) in MAPS.into_iter().zip(&mut lost) {
        let Some(value) = chunk.heightmaps.get(kind, cx, cz) else {
            continue;
        };
        if counts(kind, air, traits) {
            chunk.heightmaps.set(kind, cx, cz, value.max(here));
        } else if value == here {
            *lost = Some(kind);
        }
    }
    if lost.iter().any(Option::is_some) {
        lower(chunk, [x, y, z], lost, of);
    }
}

/// Moves the `lost` maps of a column down to the first block under `pos` that counts for each.
fn lower(
    chunk: &mut Chunk,
    [x, y, z]: Pos,
    mut lost: [Option<HeightmapKind>; MAPS.len()],
    of: impl Fn(u32) -> (bool, Option<Traits>),
) {
    let min = chunk.dimension.min_y;
    let (Ok(cx), Ok(cz)) = (usize::try_from(x & 15), usize::try_from(z & 15)) else {
        return;
    };
    // A column of water or air is one state many times, which its provider is asked of once.
    let mut previous = None;
    for at in (min..y).rev() {
        let Some(state) = chunk.block(x, at, z) else {
            continue;
        };
        if previous == Some(state) {
            continue;
        }
        previous = Some(state);
        let (air, traits) = of(state);
        let height = u16::try_from(at - min + 1).unwrap_or(0);
        for slot in &mut lost {
            if let Some(kind) = *slot
                && counts(kind, air, traits)
            {
                chunk.heightmaps.set(kind, cx, cz, height);
                *slot = None;
            }
        }
        if lost.iter().all(Option::is_none) {
            return;
        }
    }
    for kind in lost.into_iter().flatten() {
        chunk.heightmaps.set(kind, cx, cz, 0);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use orewyn_shared::world::{ChunkPos, Dimension, Formats, Strategy};

    use super::*;

    const AIR: u32 = 0;
    const STONE: u32 = 1;
    const WATER: u32 = 2;
    const LEAVES: u32 = 3;

    /// A column with stone at y 0, water up to y 9 and leaves at y 10, with its maps.
    fn column() -> Chunk {
        let formats = Formats {
            blocks: Strategy::Blocks { global_bits: 15 },
            biomes: Strategy::Biomes { global_bits: 7 },
        };
        let pos = ChunkPos { x: 0, z: 0 };
        let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, AIR, 0);
        chunk.set_block(0, 0, 0, STONE);
        for y in 1..10 {
            chunk.set_block(0, y, 0, WATER);
        }
        chunk.set_block(0, 10, 0, LEAVES);
        for (kind, y) in MAPS.into_iter().zip([10, 0, 10, 9]) {
            let mut map = [0; 256];
            map[0] = u16::try_from(y + 65).unwrap_or(0);
            chunk.heightmaps.set_map(kind, map);
        }
        chunk
    }

    fn of(state: u32) -> (bool, Option<Traits>) {
        let traits = Traits {
            hardness: 0.0,
            needs_tool: false,
            full_cube: false,
            blocks_motion: state == STONE || state == LEAVES,
            fluid: state == WATER,
            leaves: state == LEAVES,
            replaceable: false,
            conductor: false,
        };
        (state == AIR, Some(traits))
    }

    /// The y of the top block of each map in column 0.
    fn tops(chunk: &Chunk) -> [Option<i32>; 4] {
        MAPS.map(|kind| Some(i32::from(chunk.heightmaps.get(kind, 0, 0)?) - 65))
    }

    #[test]
    fn a_removed_top_moves_each_map_down_to_its_own_block() {
        let mut chunk = column();
        chunk.set_block(0, 10, 0, AIR);
        update_heights(&mut chunk, [0, 10, 0], of);
        assert_eq!(tops(&chunk), [Some(9), Some(0), Some(9), Some(9)]);
        chunk.set_block(0, 0, 0, AIR);
        update_heights(&mut chunk, [0, 0, 0], of);
        assert_eq!(tops(&chunk), [Some(9), Some(-65), Some(9), Some(9)]);
    }

    #[test]
    fn a_change_under_the_top_scans_no_column() {
        let mut chunk = column();
        chunk.set_block(0, -30, 0, AIR);
        let asked = Cell::new(0);
        update_heights(&mut chunk, [0, -30, 0], |state| {
            asked.set(asked.get() + 1);
            of(state)
        });
        assert_eq!(asked.get(), 1, "only the changed block is looked at");
        assert_eq!(tops(&chunk), [Some(10), Some(0), Some(10), Some(9)]);
    }
}
