//! The flight of a projectile in one tick. A thrown thing moves as in vanilla: gravity, then drag,
//! then the way there, which ends at the first block or entity on it. An arrow moves the way first,
//! then drag and gravity, and it stays in the block that it hits. The spit of a llama moves
//! as an arrow does and stays nowhere. The recordings in
//! `tests/vanilla/projectiles` hold both to vanilla, tick for tick.

use orewyn_shared::world::Vec3;
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::climb::{LIFT, SPEED_UP};
use super::numbers::{AIR, Motion, Numbers};
use super::struck::{Hit, Struck};

/// What is left of the velocity of a trident after an entity: it goes back a little.
const REBOUND: [f64; 3] = [-0.01, -0.1, -0.01];
/// How far back from the block that it hit an arrow stays.
const SUNK: f64 = 0.050_000_000_745_058_06;
/// The most that an entity's box grows for a hit, reached in this many ticks after the
/// second.
const MARGIN: f32 = 0.3;
const MARGIN_TICKS: f32 = 20.0;

/// Where a projectile is and how it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    /// The middle of its feet.
    pub position: [f64; 3],
    /// Blocks per tick.
    pub velocity: [f64; 3],
    /// The velocity with which it last met a block, which an arrow loses there.
    pub(super) met: [f64; 3],
    /// Ticks that it has flown.
    pub ticks: u32,
    /// It is an arrow that sticks in a block.
    pub stuck: bool,
    /// It met a wall in its last move.
    pub(super) pressed: bool,
    pub(super) wet: bool,
    pub(super) numbers: Numbers,
}

impl Flight {
    /// Whether it sticks in blocks, as arrows and tridents do.
    #[must_use]
    pub const fn is_arrow(&self) -> bool {
        matches!(self.numbers.motion, Motion::Arrow)
    }

    /// The box of the thing where it is.
    #[must_use]
    pub fn body(&self) -> Aabb {
        let [x, y, z] = self.position;
        let at = [x, y - self.numbers.sunk, z];
        Aabb::of_entity(at.into(), self.numbers.size, self.numbers.size)
    }

    /// A box around all that it can meet in its next tick: what [`Flight::advance`] may
    /// add to the velocity before the way, and the most that the box of an entity grows.
    #[must_use]
    pub(super) fn way(&self) -> Aabb {
        let Numbers {
            gravity, thrust, ..
        } = self.numbers;
        let far = self
            .velocity
            .map(|v| v.abs() * SPEED_UP + gravity.abs() + thrust + LIFT + f64::from(MARGIN));
        Aabb {
            min: std::array::from_fn(|a| self.position[a] - far[a]).into(),
            max: std::array::from_fn(|a| self.position[a] + far[a]).into(),
        }
    }

    /// Moves on by one tick among the blocks and the boxes of the entities it can hit. What
    /// sticks in a block stays.
    pub fn advance(
        &mut self,
        blocks: &dyn BlockReader,
        physics: &dyn Physics,
        targets: &[Aabb],
    ) -> Option<Hit> {
        self.ticks = self.ticks.saturating_add(1);
        if self.stuck {
            return None;
        }
        if let Motion::Rocket { angled } = self.numbers.motion {
            return self.climb(blocks, physics, targets, angled);
        }
        let Numbers {
            gravity,
            thrust,
            water,
            air,
            ..
        } = self.numbers;
        let arrow = self.is_arrow();
        let drag = f64::from(if self.wet { water } else { air });
        let goes_first = arrow || matches!(self.numbers.motion, Motion::Spit);
        if !goes_first {
            self.velocity[1] -= gravity;
            self.thrust(thrust);
            self.velocity = self.velocity.map(|v| v * drag);
        }
        let from = self.position;
        // An arrow goes the way of its velocity before the water slows it.
        let mut to = add(from, self.velocity);
        if arrow && self.wet {
            self.velocity = self.velocity.map(|v| v * drag);
        }
        let mut hit = None;
        if let Some(point) = physics.clip(blocks, from.into(), to.into()) {
            to = point.into();
            hit = Some(Hit::Block(Struck::at(from, point.into())));
        }
        // An entity before the block is hit instead.
        if let Some((t, index)) = self.entity_on_way(blocks, physics, from, to, targets) {
            to = along(from, to, t);
            hit = Some(Hit::Entity(index));
        }
        self.position = to;
        if matches!(hit, Some(Hit::Block(_))) {
            self.met = self.velocity;
        }
        if arrow {
            self.after_move(hit);
        } else if goes_first {
            self.velocity = self.velocity.map(|v| v * drag);
            self.velocity[1] -= gravity;
        }
        self.wet = physics.wet(blocks, self.body());
        hit
    }

    /// Speeds up by `by` the way that the thing flies.
    fn thrust(&mut self, by: f64) {
        let speed = self.velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
        if by > 0.0 && speed > 0.0 {
            self.velocity = self.velocity.map(|v| v + v / speed * by);
        }
    }

    /// What an arrow does after its way: it sinks into a block, or slows and falls.
    fn after_move(&mut self, hit: Option<Hit>) {
        match hit {
            Some(Hit::Block(_)) => {
                let sign = |v: f64| if v == 0.0 { 0.0 } else { v.signum() };
                self.position = add(self.position, self.velocity.map(|v| -sign(v) * SUNK));
                self.velocity = [0.0; 3];
                self.stuck = true;
            }
            // The hit settles what becomes of it.
            Some(Hit::Entity(_)) if !self.numbers.rebounds => {}
            _ => {
                if hit.is_some() {
                    self.velocity = [0, 1, 2].map(|a| self.velocity[a] * REBOUND[a]);
                }
                if !self.wet {
                    self.velocity = self.velocity.map(|v| v * f64::from(AIR));
                }
                self.velocity[1] -= self.numbers.gravity;
            }
        }
    }

    /// The nearest entity on the way, with the share of the way at which it is met.
    pub(super) fn entity_on_way(
        &self,
        blocks: &dyn BlockReader,
        physics: &dyn Physics,
        from: [f64; 3],
        to: [f64; 3],
        targets: &[Aabb],
    ) -> Option<(f64, usize)> {
        let margin = f64::from(self.margin());
        // A trident looks for an entity as a thrown thing does.
        let as_arrow = self.is_arrow() && !self.numbers.rebounds;
        let mut nearest = None;
        for (index, target) in targets.iter().enumerate() {
            let limit = nearest.map_or(1.0, |(t, _)| t);
            // An arrow that only grazes the grown box needs a clear way to the middle.
            let own = as_arrow
                .then(|| target.entered(from.into(), to.into(), limit))
                .flatten();
            let found = own.or_else(|| {
                let t = target
                    .shrunk(-margin)
                    .entered(from.into(), to.into(), limit)?;
                let middle = Vec3::new(
                    f64::midpoint(target.min.x, target.max.x),
                    f64::midpoint(target.min.y, target.max.y),
                    f64::midpoint(target.min.z, target.max.z),
                );
                let hidden = as_arrow
                    && physics
                        .clip(blocks, along(from, to, t).into(), middle)
                        .is_some();
                (!hidden).then_some(t)
            });
            if let Some(t) = found {
                nearest = Some((t, index));
            }
        }
        nearest
    }

    /// How far the box of an entity grows for this tick.
    #[expect(clippy::cast_precision_loss, reason = "clamped long before it matters")]
    pub(crate) fn margin(&self) -> f32 {
        let grown = (self.ticks.min(100) as f32 - 2.0) / MARGIN_TICKS;
        grown.clamp(0.0, MARGIN)
    }
}

pub(super) fn add([x, y, z]: [f64; 3], [dx, dy, dz]: [f64; 3]) -> [f64; 3] {
    [x + dx, y + dy, z + dz]
}

/// The point at the share `t` of the way from `from` to `to`.
fn along(from: [f64; 3], to: [f64; 3], t: f64) -> [f64; 3] {
    let [x, y, z] = from;
    [
        x + t * (to[0] - x),
        y + t * (to[1] - y),
        z + t * (to[2] - z),
    ]
}
