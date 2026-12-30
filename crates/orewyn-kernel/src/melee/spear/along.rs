//! What a spear meets: everything on the line of the look between its nearest and farthest
//! reach, up to the first block, as vanilla's `ProjectileUtil.getHitEntitiesAlong`.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::combat::{Living, cos, sin};
use crate::kernel::entities::wounds::mob_box;
use crate::kernel::projectiles::Blocks;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// The nearest and the farthest that a spear hits, then those of a creative player.
const REACH: (f64, f64) = (2.0, 4.5);
const CREATIVE_REACH: (f64, f64) = (2.0, 6.5);
/// How much the box of a target grows on each side.
const MARGIN: f64 = 0.125;
const RADIANS: f32 = 0.017_453_292;

/// The direction that one at `at` looks.
pub(super) fn look(at: Position) -> [f64; 3] {
    let (yaw, pitch) = (f64::from(at.yaw * RADIANS), f64::from(at.pitch * RADIANS));
    [-sin(yaw) * cos(pitch), -sin(pitch), cos(yaw) * cos(pitch)].map(f64::from)
}

/// The part of `way` that goes along `look`.
pub(super) fn towards(look: [f64; 3], way: [f64; 3]) -> f64 {
    (0..3).map(|a| look[a] * way[a]).sum()
}

impl State {
    /// The players and mobs that a spear of `attacker`, who looks along `look` and went
    /// `way` in the last tick, meets.
    pub(super) fn along(
        &mut self,
        attacker: EntityId,
        look: [f64; 3],
        way: [f64; 3],
    ) -> Vec<EntityId> {
        let (Some((at, _, eye)), Some(world)) =
            (self.box_of(attacker), self.members.get(&attacker).cloned())
        else {
            return Vec::new();
        };
        let (near, far) = if self.mode_of(attacker) == GameMode::Creative {
            CREATIVE_REACH
        } else {
            REACH
        };
        let eyes = [at.x, at.y + eye, at.z];
        let point = |far: f64| -> [f64; 3] { std::array::from_fn(|a| eyes[a] + look[a] * far) };
        // It reaches farther by what its holder went forward.
        let mut to = point(far + towards(look, way).max(0.0));
        let block = self.chunks.get(&world).and_then(|chunks| {
            let physics = chunks.providers.physics.as_ref()?;
            physics.clip(&Blocks(chunks), eyes.into(), to.into())
        });
        if let Some(block) = block {
            to = block.into();
            if towards(look, std::array::from_fn(|a| to[a] - eyes[a])) < near {
                return Vec::new();
            }
        }
        let from = point(near);
        let meets = |body: Aabb| {
            let [low, high] = [body.min, body.max].map(<[f64; 3]>::from);
            let inside = (0..3).all(|a| (low[a]..high[a]).contains(&from[a]));
            let grown = body.shrunk(-MARGIN);
            inside || grown.entered(from.into(), to.into(), 1.0).is_some()
        };
        let own = self.entities.riding.vehicle_of(attacker);
        let mut met = Vec::new();
        for target in self.players_of(&world) {
            let safe = matches!(
                self.mode_of(target),
                GameMode::Creative | GameMode::Spectator
            );
            let body = self.box_of(target).map(|(_, body, _)| body);
            if !safe
                && !self.deaths.is_dead(target)
                && body.is_some_and(meets)
                && self.may_hurt(attacker, target)
            {
                met.push(target);
            }
        }
        let area = Aabb {
            min: std::array::from_fn::<_, 3, _>(|a| from[a].min(to[a]) - 1.0).into(),
            max: std::array::from_fn::<_, 3, _>(|a| from[a].max(to[a]) + 1.0).into(),
        };
        for target in self.entities.all.near(&world, &area) {
            let body = self.entities.all.get(&target).and_then(mob_box);
            if Some(target) != own && body.is_some_and(meets) && self.mob_at(target).is_some() {
                met.push(target);
            }
        }
        met
    }

    /// The players of one world.
    pub(super) fn players_of(&self, world: &str) -> Vec<EntityId> {
        let here = |p: &EntityId| self.members.get(p).is_some_and(|w| w == world);
        self.players.values().copied().filter(here).collect()
    }

    /// A player or mob that was met, as a living entity.
    pub(super) fn victim(&mut self, target: EntityId) -> Option<Living> {
        match self.mob_at(target) {
            Some(mob) => Some(mob.living),
            None => self
                .members
                .contains_key(&target)
                .then(|| self.fighter(target).living.clone()),
        }
    }
}
