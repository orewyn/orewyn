//! The parts of the ender dragon: what of it can be hit, and where each part is, as
//! `EnderDragon` of 26.4.1 places them
//! ([ADR-2884](../../../../docs/adr/ADR-2884-the-ender-dragon-flies-and-is-hit-in-parts.md)).
//!
//! `ponytail:` the parts lie as those of a dragon that flies level and straight; vanilla
//! also bends them by how it climbed and turned in the last ticks. Upgrade path: keep that
//! history with the body.

use orewyn_shared::world::physics::Aabb;

use super::Entity;
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::MetadataValue;

pub(crate) const DRAGON: &str = "ender_dragon";
/// Where the entity data keeps the phase, and the three phases in which the dragon sits.
const PHASE: u8 = 16;
const SITTING: [i32; 3] = [5, 6, 7];

/// Whether this entity is an ender dragon.
pub(crate) fn is_dragon(e: &Entity) -> bool {
    e.kind.info().is_some_and(|k| k.name == DRAGON)
}

/// The boxes of the parts of a dragon, the head and the neck first; `None` for every other entity.
pub(crate) fn parts(e: &Entity) -> Option<[Aabb; 8]> {
    let sits = e.metadata.iter().any(|(index, value)| {
        *index == PHASE && matches!(value, MetadataValue::Int(phase) if SITTING.contains(phase))
    });
    is_dragon(e).then(|| boxes(e.position, e.rotation[0], if sits { -1.0 } else { 0.0 }))
}

/// How many of the first parts take a hit whole: the head and the neck.
pub(crate) const BARE: usize = 2;

/// The parts of a dragon at `at` with the yaw `yaw`. Its head is where the yaw of another
/// mob would put its back.
fn boxes(at: [f64; 3], yaw: f32, head_drop: f64) -> [Aabb; 8] {
    let (sin, cos) = f64::from(yaw).to_radians().sin_cos();
    let [x, y, z] = at;
    let part = |dx: f64, dy: f64, dz: f64, width: f64, height: f64| {
        Aabb::of_entity([x + dx, y + dy, z + dz], width, height)
    };
    // `ahead` is towards the head, `side` across.
    let along = |ahead: f64, dy: f64, width: f64, height: f64| {
        part(sin * ahead, dy, -cos * ahead, width, height)
    };
    let wing = |side: f64| part(cos * side, 2.0, sin * side, 4.0, 2.0);
    [
        along(6.5, head_drop, 1.0, 1.0),
        along(5.5, head_drop, 3.0, 3.0),
        along(0.5, 0.0, 5.0, 3.0),
        along(-3.5, 1.5, 2.0, 2.0),
        along(-5.5, 1.5, 2.0, 2.0),
        along(-7.5, 1.5, 2.0, 2.0),
        wing(4.5),
        wing(-4.5),
    ]
}

impl State {
    /// Whether a swing reaches the mob. A dragon is reached by the parts that the swing
    /// may have met.
    pub(super) fn reaches_mob(
        &self,
        attacker: EntityId,
        (target, head): (EntityId, bool),
        at: [f64; 3],
        (width, height): (f64, f64),
    ) -> bool {
        let Some(parts) = self.entities.all.get(&target).and_then(parts) else {
            return self.attack_reaches(attacker, Aabb::of_entity(at, width, height));
        };
        let (bare, scaled) = parts.split_at(BARE);
        let met = if head { bare } else { scaled };
        met.iter().any(|&part| self.attack_reaches(attacker, part))
    }

    pub(super) fn hits_dragon(&self, id: EntityId) -> bool {
        self.entities.all.get(&id).is_some_and(is_dragon)
    }

    /// What is left of a hit on a dragon anywhere but on its head or neck, as `EnderDragon.hurt`.
    pub(super) fn past_scales(&self, blow: &Blow, amount: f32) -> f32 {
        if blow.on_hit.head || !self.hits_dragon(blow.target) {
            return amount;
        }
        amount / 4.0 + amount.min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_is_behind_the_yaw() {
        let [head, _, body, tail, ..] = boxes([0.0; 3], 0.0, 0.0);
        assert!((head.min[2] - -7.0).abs() < 1e-9);
        assert!((body.min[2] - -3.0).abs() < 1e-9);
        assert!((tail.min[2] - 2.5).abs() < 1e-9);
    }
}
