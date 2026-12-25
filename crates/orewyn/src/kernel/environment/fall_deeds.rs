//! What falling tells the player's advancements: where a fall started and ended, the burst
//! that threw the player up, and the slide down a honey block.

use orewyn_shared::world::behaviour::BlockView as _;

use crate::model::Deed;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::surroundings::floor;

/// Half the width of a player.
const HALF: f64 = 0.3;
/// The height of a player, less a little so that it ends inside its own blocks.
const TALL: f64 = 1.79;
/// The top of a honey block above its position.
const TOP: f64 = 0.9375;
/// How far off the middle of a honey block a player beside it is at least.
const BESIDE: f64 = 0.4375 + HALF;
const EPSILON: f64 = 1.0e-7;

impl State {
    /// Vanilla's `HoneyBlock.isSlidingDown`, for a player that moved down to `at` in the air.
    /// Tells the advancements of the slide.
    pub(super) fn slid_down(&mut self, player: EntityId, at: [f64; 3]) -> bool {
        let Some(pos) = self.honey_beside(player, at) else {
            return false;
        };
        if let Some(block) = self.deed_block(player, pos) {
            self.deed(player, || Deed::SlidDown(block));
        }
        true
    }

    /// The honey block whose side the body at `at` touches.
    fn honey_beside(&self, player: EntityId, [x, y, z]: [f64; 3]) -> Option<[i32; 3]> {
        let cells = self.cells_of(player)?;
        let span = |low: f64, high: f64| floor(low)..=floor(high);
        span(x - HALF, x + HALF)
            .flat_map(|bx| span(y, y + TALL).map(move |by| (bx, by)))
            .flat_map(|(bx, by)| span(z - HALF, z + HALF).map(move |bz| [bx, by, bz]))
            .find(|&[bx, by, bz]| {
                let off = |p: f64, b: i32| (f64::from(b) + 0.5 - p).abs() + EPSILON > BESIDE;
                y <= f64::from(by) + TOP - EPSILON
                    && (off(x, bx) || off(z, bz))
                    && cells
                        .chunks
                        .state([bx, by, bz])
                        .and_then(|state| cells.registry.block_name(state))
                        == Some("minecraft:honey_block")
            })
    }

    /// The first move down of a fall, from `from`.
    pub(super) fn fall_started(&mut self, player: EntityId, from: [f64; 3]) {
        let exposure = self.exposure(player);
        exposure.fall_start = Some(from);
        // Vanilla tells of a burst here, at the top of the throw.
        let Some(burst) = exposure.blown_from.filter(|b| b.from[1] <= from[1]) else {
            return;
        };
        if let Some(impact) = self.whereabouts(player, burst.from) {
            let cause = burst.cause.to_owned();
            self.deed(player, || Deed::FellAfterExplosion { impact, cause });
        }
    }

    /// The fall that is under way, if any, ends where the player is.
    pub(super) fn fall_ended(&mut self, player: EntityId) {
        let Some(from) = self.exposure(player).fall_start.take() else {
            return;
        };
        if let Some(start) = self.whereabouts(player, from) {
            self.deed(player, || Deed::Fell { start });
        }
    }
}
