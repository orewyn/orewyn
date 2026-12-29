//! The blocks that hurt a vehicle or a loose entity whose box reaches into them.

use orewyn_shared::world::behaviour::BlockView as _;

use super::block_of;
use crate::kernel::chunks::WorldChunks;

/// What a box is inside of by less than this, it only touches.
const TOUCH: f64 = 1.0e-5;

/// What hurts in the blocks around a box: the damage of each, or zero.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Hazards {
    pub fire: f32,
    pub lava: bool,
    pub cactus: bool,
}

/// The hazards that the box with its feet at `position` reaches into.
pub(crate) fn hazards(
    chunks: &WorldChunks,
    [x, y, z]: [f64; 3],
    width: f64,
    height: f64,
) -> Hazards {
    let half = width / 2.0;
    let low = block_of([x - half + TOUCH, y + TOUCH, z - half + TOUCH]);
    let high = block_of([x + half - TOUCH, y + height - TOUCH, z + half - TOUCH]);
    let mut found = Hazards::default();
    for bx in low[0]..=high[0] {
        for by in low[1]..=high[1] {
            for bz in low[2]..=high[2] {
                let state = chunks.state([bx, by, bz]);
                let name = state.and_then(|s| chunks.registry()?.block_name(s));
                match name {
                    Some("minecraft:fire") => found.fire = found.fire.max(1.0),
                    Some("minecraft:soul_fire") => found.fire = found.fire.max(2.0),
                    Some("minecraft:lava" | "minecraft:lava_cauldron") => found.lava = true,
                    Some("minecraft:cactus") => found.cactus = true,
                    _ => {}
                }
            }
        }
    }
    found
}
