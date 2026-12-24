//! A wind charge that meets something: it bursts, as vanilla's `WindCharge`.

use orewyn_shared::world::physics::{Aabb, Physics};

use super::step::Blocks;
use super::{Hit, Shot, Struck};
use crate::kernel::melee::Projectile;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The reach of the burst and how much harder than an explosion it pushes.
const RADIUS: f32 = 1.2;
const PUSH: f64 = 1.22_f32 as f64;
const DAMAGE: f32 = 1.0;
/// How far from the face of a block the burst is.
const OFF_FACE: f64 = 0.25;
/// How far to each side of the point the face is looked for.
const NUDGE: f64 = 1.0e-4;

/// The way out of the face of a block that a flight with `velocity` met at `struck`: the axis
/// along which a step back is free.
fn normal(
    blocks: &Blocks<'_>,
    physics: &dyn Physics,
    struck: Struck,
    velocity: [f64; 3],
) -> [f64; 3] {
    let sign = velocity.map(|v| if v < 0.0 { -1.0 } else { 1.0 });
    let free = |axis: usize| {
        let at: [f64; 3] = std::array::from_fn(|a| {
            let step = if a == axis { -NUDGE } else { NUDGE };
            struck.point[a] + sign[a] * step
        });
        physics.is_free(blocks, Aabb::of_entity(at, NUDGE / 10.0, NUDGE / 10.0))
    };
    let axis = (0..3).filter(|&a| velocity[a] != 0.0).find(|&a| free(a));
    std::array::from_fn(|a| if Some(a) == axis { -sign[a] } else { 0.0 })
}

impl State {
    /// Bursts where the charge met `target`, or the block of `hit`.
    pub(super) fn wind_charge_hit(
        &mut self,
        id: EntityId,
        shot: &Shot,
        hit: Hit,
        target: Option<EntityId>,
    ) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world.clone()) else {
            return;
        };
        let mut at = shot.flight.position;
        if let Some(target) = target.filter(|t| self.members.contains_key(t)) {
            let blow = Projectile {
                attacker: shot.owner,
                velocity: shot.flight.velocity,
                kind: "wind_charge",
                amount: DAMAGE,
                knocks_back: true,
                shove: None,
            };
            self.projectile_hit(target, &blow);
        }
        if let Hit::Block(struck) = hit
            && let Some(chunks) = self.chunks.get(&world)
            && let Some(physics) = chunks.providers.physics.as_ref()
        {
            let out = normal(&Blocks(chunks), &**physics, struck, shot.flight.velocity);
            at = std::array::from_fn(|a| struck.point[a] + out[a] * OFF_FACE);
        }
        self.remove_entity(id);
        self.wind_burst(&world, at, RADIUS, PUSH, shot.owner);
    }
}
