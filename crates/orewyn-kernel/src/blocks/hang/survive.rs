//! Whether what hangs still does, as vanilla looks every 100 ticks: its box is free of blocks
//! and the blocks behind it hold it. What does not drops.

use orewyn_shared::world::SavedPlaced;
use orewyn_shared::world::physics::Physics;

use super::geometry;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::projectiles::Blocks;
use crate::kernel::structure_blocks::placed_box;
use crate::kernel::tick::State;
use crate::model::item::has_flag;

/// The ticks from one look at a hanging entity to the next.
const EVERY: u64 = 100;
/// How much smaller the box is than the entity, so that what it only touches is not in it.
const TOUCH: f64 = 1.0e-7;

impl State {
    /// Drops the frames and paintings whose turn it is and that nothing holds any more.
    ///
    /// `ponytail:` two that overlap both stay. Upgrade path: vanilla's `canCoexist`, once
    /// something but placement, which refuses it, can make them overlap.
    pub(crate) fn tick_hanging(&mut self) {
        let mut fallen = Vec::new();
        for (world, chunks) in &self.chunks {
            let Some(physics) = chunks.providers.physics.as_deref() else {
                continue;
            };
            for chunk in chunks.placed_chunks() {
                for placed in chunk.placed.iter().flatten() {
                    let Some(([x, _, z], _)) = placed.hangs() else {
                        continue;
                    };
                    // Each at its own tick, so that a wall of frames does not look at once.
                    let turn = (self.tick + u64::from(placed.uuid[15])).is_multiple_of(EVERY);
                    let size = || self.hanging_size(placed);
                    if turn
                        && self.activity.in_footprint(world, x, z)
                        && !has_flag(&placed.nbt, "Fixed")
                        && !survives(chunks, physics, placed, size())
                    {
                        fallen.push((world.clone(), placed.clone()));
                    }
                }
            }
        }
        for (world, placed) in fallen {
            self.break_hanging(&world, &placed, false);
        }
    }
}

fn survives(
    chunks: &WorldChunks,
    physics: &dyn Physics,
    placed: &SavedPlaced,
    size: [u8; 2],
) -> bool {
    let Some((block, face)) = placed.hangs() else {
        return true;
    };
    let body = placed_box(placed, size).shrunk(TOUCH);
    physics.is_free(&Blocks(chunks), body)
        && geometry::cells(block, face, size)
            .into_iter()
            .all(|cell| geometry::supports(chunks, cell, face) != Some(false))
}
