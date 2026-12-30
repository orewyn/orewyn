//! The pose of a player, its box and its eyes, as vanilla has them.

use orewyn_shared::world::physics::{Aabb, BlockReader};

use super::WIDTH;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Stance};

/// The heights of a player: standing, sneaking, and flat ([`Stance::is_flat`]).
pub(super) const HEIGHTS: [f64; 3] = [1.8, 1.5, 0.6];
/// Vanilla's eye heights in the same poses.
const EYES: [f64; 3] = [1.62, 1.27, 0.4];
/// The index in `HEIGHTS` and `EYES` of the pose of a player.
pub(super) fn pose(stance: Stance) -> usize {
    if stance.is_flat() {
        2
    } else {
        usize::from(stance.sneaking)
    }
}

/// How high above the feet the eyes of a player are in the pose that they are in.
pub(crate) fn eye_height(stance: Stance) -> f64 {
    EYES.get(pose(stance)).copied().unwrap_or(EYES[0])
}

impl State {
    /// How tall the player is in the pose that they are in.
    pub(crate) fn player_height(&self, player: EntityId) -> f64 {
        let stance = self
            .bodies
            .get(&player)
            .map(|b| b.stance)
            .unwrap_or_default();
        HEIGHTS.get(pose(stance)).copied().unwrap_or(HEIGHTS[0])
    }

    /// Whether the blocks around a player leave room for the flat box only. As in
    /// vanilla, a spectator, a sleeper and a rider do not crawl.
    fn crawls(&self, player: EntityId, p: &Position, stance: Stance) -> bool {
        let spectates = self
            .worlds
            .client_of(player)
            .is_some_and(|c| c.mode == GameMode::Spectator);
        if spectates
            || stance.sleeping.is_some()
            || self.entities.riding.vehicle_of(player).is_some()
        {
            return false;
        }
        self.physics_of(player).is_some_and(|physics| {
            let blocks = self.loaded(player);
            let fits =
                |height| physics.is_free(&blocks, Aabb::of_entity(p.block().into(), WIDTH, height));
            !fits(HEIGHTS[1]) && fits(HEIGHTS[2])
        })
    }

    /// Sprinting with the feet in water is swimming.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    fn swims(&self, player: EntityId, p: &Position) -> bool {
        self.physics_of(player).is_some_and(|physics| {
            let [x, y, z] = p.block().map(|v| v.floor() as i32);
            self.loaded(player)
                .block(x, y, z)
                .is_some_and(|s| physics.is_water(s))
        })
    }

    /// Sets the poses that follow from the blocks around each player.
    pub(crate) fn update_poses(&mut self) {
        let poses: Vec<(EntityId, bool, bool)> = self
            .bodies
            .iter()
            .filter_map(|(&e, body)| {
                let p = self.activity.positions.get(&e)?;
                let swims = body.stance.sprinting && self.swims(e, p);
                Some((e, swims, self.crawls(e, p, body.stance)))
            })
            .collect();
        for (entity, swims, crawls) in poses {
            let stance = &mut self.body(entity).stance;
            stance.swimming = swims;
            stance.crawling = crawls;
        }
    }
}
