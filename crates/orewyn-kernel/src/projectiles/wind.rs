//! A wind charge that meets something: it bursts, as vanilla's `WindCharge` and
//! `BreezeWindCharge`.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::physics::{Aabb, Physics};

use super::step::Blocks;
use super::{Hit, Shot, Struck, Thrown};
use crate::kernel::explosion::BREEZE_CHARGE;
use crate::kernel::melee::Projectile;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;

/// How far above the top of the world a charge bursts by itself.
const ABOVE_WORLD: i32 = 30;
const DAMAGE: f32 = 1.0;
/// How far from the face of a block the burst is.
const OFF_FACE: f64 = 0.25;
/// How far to each side of the point the face is looked for.
const NUDGE: f64 = 1.0e-4;

/// The reach of the burst of a charge of `kind`, how much harder than an explosion it
/// pushes, and what it is told as.
fn gust(kind: Thrown) -> (f32, f64, &'static str) {
    match kind {
        Thrown::BreezeWindCharge => (3.0, 1.0, BREEZE_CHARGE),
        _ => (1.2, f64::from(1.22_f32), "minecraft:wind_charge"),
    }
}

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
        physics.is_free(
            blocks,
            Aabb::of_entity(at.into(), NUDGE / 10.0, NUDGE / 10.0),
        )
    };
    let axis = (0..3).filter(|&a| velocity[a] != 0.0).find(|&a| free(a));
    std::array::from_fn(|a| if Some(a) == axis { -sign[a] } else { 0.0 })
}

impl State {
    /// Ends a charge or a fireball that left the world, as vanilla does: it is gone far above
    /// the world, where a charge bursts, and where no chunk is loaded. Returns whether it did.
    pub(super) fn left_world(&mut self, id: EntityId, world: &str, shot: &Shot) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let at = shot.flight.position;
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let [x, y, z] = at.map(|v| v.floor() as i32);
        let high = y > 0 && !chunks.inside_height(y.saturating_sub(ABOVE_WORLD));
        if !high && chunks.full(ChunkPos::of_block(x, z)).is_some() {
            return false;
        }
        self.remove_entity(id);
        if high && shot.kind.gusts() {
            let (radius, push, cause) = gust(shot.kind);
            self.wind_burst(world, at, radius, push, shot.owner, cause);
        }
        if high && shot.kind.explodes() {
            self.hurting_explodes(world, at, shot);
        }
        true
    }

    /// Bursts where the charge met `target`, or the block of `hit`.
    pub(super) fn wind_charge_hit(
        &mut self,
        id: EntityId,
        shot: &Shot,
        hit: Hit,
        target: Option<EntityId>,
    ) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        let mut at = shot.flight.position;
        if let Some(target) = target {
            let blow = Projectile {
                attacker: shot.owner,
                direct: Some(shot.kind.entity()),
                velocity: shot.flight.velocity,
                kind: "wind_charge",
                amount: DAMAGE,
                knocks_back: true,
                shove: None,
            };
            self.projectile_hit(target, &blow);
            self.harm_vehicle(&world, target, Harm::hit(DAMAGE, shot.owner));
            self.hit_crystal(&world, target, shot.owner);
            self.hit_hanging(&world, target, shot.owner, true);
        }
        if let Hit::Block(struck) = hit
            && let Some(chunks) = self.chunks.get(&world)
            && let Some(physics) = chunks.providers.physics.as_ref()
        {
            let out = normal(&Blocks(chunks), &**physics, struck, shot.flight.velocity);
            at = std::array::from_fn(|a| struck.point[a] + out[a] * OFF_FACE);
        }
        self.remove_entity(id);
        let (radius, push, cause) = gust(shot.kind);
        self.wind_burst(&world, at, radius, push, shot.owner, cause);
    }
}
