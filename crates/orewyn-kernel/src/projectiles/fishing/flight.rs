//! How the bobber flies, floats and hangs.

use std::sync::Arc;

use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::physics::{Aabb, Physics};
use orewyn_shared::world::ticks::TickRandom;

use super::super::launch::{RADIANS, unit};
use super::super::step::{Blocks, facing};
use super::bite::float;
use super::plugins::Pending;
use super::{Bobber, Phase, border, water};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::combat::{cos, sin};
use crate::kernel::drops::block_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The width and height of a bobber.
pub(super) const SIZE: f64 = 0.25;
const GRAVITY: f64 = 0.029_999_999_329_447_746;
const DRAG: f64 = 0.92;
/// Ticks on the ground after which the bobber goes.
const LIFE: u32 = 1200;
/// The least motion that the blocks did not allow, which counts as a collision.
const BLOCKED: f64 = 1.0e-7;

/// Where a cast starts and how fast it flies.
pub(super) fn thrown_from(
    at: [f64; 3],
    eyes: f64,
    [yaw, pitch]: [f32; 2],
    random: &mut TickRandom,
) -> ([f64; 3], [f64; 3]) {
    let turned = -yaw * RADIANS - std::f32::consts::PI;
    let (cos_yaw, sin_yaw) = (cos(f64::from(turned)), sin(f64::from(turned)));
    let level = -cos(f64::from(-pitch * RADIANS));
    let lift = sin(f64::from(-pitch * RADIANS));
    let start = [
        at[0] - f64::from(sin_yaw) * 0.3,
        at[1] + eyes,
        at[2] - f64::from(cos_yaw) * 0.3,
    ];
    let way = [
        f64::from(-sin_yaw),
        f64::from((-(lift / level)).clamp(-5.0, 5.0)),
        f64::from(-cos_yaw),
    ];
    let length = way.iter().map(|v| v * v).sum::<f64>().sqrt();
    let velocity =
        way.map(|v| v * (0.6 / length + 0.5 + 0.010_336_5 * (unit(random) - unit(random))));
    (start, velocity)
}

impl State {
    /// One tick of a bobber. Returns whether it goes on.
    pub(super) fn step_bobber(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
    ) -> bool {
        // It stands where it is until the plugins have decided what it hooks.
        if matches!(bobber.pending, Some(Pending::Hook(_))) {
            return true;
        }
        bobber.ticks = bobber.ticks.saturating_add(1);
        bobber.lying = if bobber.on_ground {
            bobber.lying + 1
        } else {
            0
        };
        if bobber.lying >= LIFE {
            return false;
        }
        let Some(physics) = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.physics.as_ref().map(Arc::clone))
        else {
            return true;
        };
        let Some(e) = self.entities.all.get(&bobber.entity) else {
            return false;
        };
        let (mut position, mut velocity) = (e.position, e.velocity);
        let bounds = self.border_of(world).bounds();
        let Some(chunks) = self.chunks.get(world) else {
            return true;
        };
        let block = block_of(position);
        let depth = water::height(chunks, block);
        match bobber.phase {
            Phase::Flying if depth > 0.0 => {
                velocity = [velocity[0] * 0.3, velocity[1] * 0.2, velocity[2] * 0.3];
                bobber.phase = Phase::Bobbing;
                self.move_bobber(bobber, position, velocity);
                return true;
            }
            Phase::Flying => {
                bobber.left_owner |= !self.in_reach_of_owner(player, world, position, velocity);
                self.hook(player, world, bobber, (&*physics, &bounds), &mut velocity);
            }
            Phase::Hooked(target) => {
                if let Some(at) = self.hang(world, target) {
                    self.move_bobber(bobber, at, [0.0; 3]);
                } else {
                    self.show_hooked(bobber, None);
                    bobber.phase = Phase::Flying;
                }
                return true;
            }
            Phase::Bobbing => float(bobber, depth, position, &mut velocity),
        }
        if let Phase::Hooked(_) = bobber.phase {
            bobber.on_ground = false;
            self.move_bobber(bobber, position, [0.0; 3]);
            return true;
        }
        let Some(chunks) = self.chunks.get(world) else {
            return true;
        };
        if depth <= 0.0 && !bobber.on_ground {
            velocity[1] -= GRAVITY;
        }
        let around = (&*physics, &bounds);
        collide(bobber, chunks, around, &mut position, &mut velocity);
        self.move_bobber(bobber, position, velocity.map(|v| v * DRAG));
        true
    }

    fn move_bobber(&mut self, bobber: &Bobber, position: [f64; 3], velocity: [f64; 3]) {
        if let Some(e) = self.entities.all.get_mut(&bobber.entity) {
            e.position = position;
            e.velocity = velocity;
            e.on_ground = bobber.on_ground;
            if velocity.iter().any(|v| v.abs() > 0.0) {
                e.rotation = facing(velocity);
            }
        }
    }
}

/// Moves a bobber by its velocity as far as the blocks and the border let it.
fn collide(
    bobber: &mut Bobber,
    chunks: &WorldChunks,
    (physics, bounds): (&dyn Physics, &Bounds),
    position: &mut [f64; 3],
    velocity: &mut [f64; 3],
) {
    let body = Aabb::of_entity((*position).into(), SIZE, SIZE);
    let moved = physics.collide(
        &Blocks(chunks),
        body,
        (*velocity).into(),
        0.0,
        bobber.on_ground,
    );
    let moved = border::held(bounds, *position, SIZE, moved.into());
    let falling = velocity[1] < 0.0;
    let mut wall = false;
    bobber.on_ground = false;
    for (axis, ((at, speed), moved)) in position
        .iter_mut()
        .zip(velocity.iter_mut())
        .zip(moved)
        .enumerate()
    {
        *at += moved;
        if (moved - *speed).abs() > BLOCKED {
            bobber.on_ground |= axis == 1 && falling;
            wall |= axis != 1;
            *speed = 0.0;
        }
    }
    if bobber.phase == Phase::Flying && (bobber.on_ground || wall) {
        *velocity = [0.0; 3];
    }
}
