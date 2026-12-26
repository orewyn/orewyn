//! Channeling: in a thunderstorm, a thrown trident calls lightning on an entity that it
//! hurts and on a lightning rod that it hits, where each sees the sky.

use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use super::Struck;
use crate::kernel::lightning::Cause;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// How far inside the block that it hit a bolt comes down, as vanilla's
/// `clampLocationWithin`.
const INSIDE: f64 = 1.0e-5;

impl State {
    /// The trident hurt `target`.
    pub(super) fn channel_entity(&mut self, world: &str, target: EntityId, by: Option<EntityId>) {
        let player = self.members.contains_key(&target);
        let at = if player {
            self.activity.positions.get(&target).map(Position::block)
        } else if let Some(entity) = self.entities.all.get(&target) {
            Some(entity.position)
        } else {
            let carts = self.known_carts(world);
            carts
                .into_iter()
                .find_map(|(id, at)| (id == target).then_some(at))
        };
        let Some(at) = at else {
            return;
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let block = at.map(|v| v.floor() as i32);
        let category = if player {
            SoundCategory::Player
        } else {
            SoundCategory::Neutral
        };
        self.channel(world, block, at, Cause::Channeling { by, category });
    }

    /// The trident hit a block, which draws lightning if it is a lightning rod.
    pub(super) fn channel_block(&mut self, world: &str, struck: Struck, by: Option<EntityId>) {
        let rod = self.chunks.get(world).is_some_and(|chunks| {
            let name = chunks
                .state(struck.block)
                .and_then(|s| chunks.registry()?.block_name(s));
            // All of `#lightning_rods`, of every copper age.
            name.is_some_and(|n| n.ends_with("lightning_rod"))
        });
        if rod {
            let at = within(struck);
            let category = SoundCategory::Neutral;
            self.channel(world, struck.block, at, Cause::Channeling { by, category });
        }
    }

    fn channel(&mut self, world: &str, block: Pos, at: [f64; 3], cause: Cause) {
        let open = self.chunks.get(world).is_some_and(|chunks| {
            chunks.thunders() && chunks.light(block).is_none_or(|(sky, _)| sky >= 15)
        });
        if open {
            self.lightning_strikes(world, at, cause);
        }
    }
}

/// The point where the block was hit, held inside the block.
fn within(struck: Struck) -> [f64; 3] {
    std::array::from_fn(|a| {
        let low = f64::from(struck.block[a]);
        struck.point[a].clamp(low + INSIDE, low + 1.0 - INSIDE)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bolt_comes_down_inside_the_block_that_was_hit() {
        let struck = Struck {
            block: [2, -60, 3],
            point: [2.5, -59.0, 3.0],
        };
        let [x, y, z] = within(struck);
        assert!((x - 2.5).abs() < INSIDE, "{x}");
        assert!(y < -59.0 && z > 3.0, "{y} {z}");
    }
}
