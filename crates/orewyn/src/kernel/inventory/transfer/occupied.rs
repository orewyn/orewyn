//! Who keeps a full block from being put somewhere, as vanilla's `isUnobstructed`.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;

use crate::kernel::tick::State;
use crate::model::GameMode;

/// The width and height of a player, and of an armour stand.
const PLAYER: (f64, f64) = (0.6, 1.8);
const STAND: (f64, f64) = (0.5, 1.975);

impl State {
    /// Whether a player who is no spectator, a mob or an armour stand is in the block at `pos`.
    pub(super) fn body_in(&self, world: &str, pos: Pos) -> bool {
        let cell = pos.map(f64::from);
        let block = Aabb {
            min: cell,
            max: cell.map(|v| v + 1.0),
        };
        let hits = |at: [f64; 3], (width, height): (f64, f64)| {
            Aabb::of_entity(at, width, height).intersects(&block)
        };
        let players = self.players.values().any(|p| {
            let there = self.members.get(p).is_some_and(|w| w == world);
            let at = self.parts.positions.get(p).map(|at| [at.x, at.y, at.z]);
            there
                && self.mode_of(*p) != GameMode::Spectator
                && at.is_some_and(|at| hits(at, PLAYER))
        });
        let mut mobs = self.entities.all.values().filter(|e| e.world == world);
        let mob = mobs.any(|e| {
            let size = e.natural.map(|n| (n.width, n.height));
            size.is_some_and(|size| hits(e.position, size))
        });
        let stand = self.chunks.get(world).is_some_and(|c| {
            let mut near = c.placed_near(pos).into_iter();
            near.any(|p| p.hangs().is_none() && hits(p.position, STAND))
        });
        players || mob || stand
    }
}
