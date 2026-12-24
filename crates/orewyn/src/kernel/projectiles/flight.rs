//! The flight of a projectile in one tick. A thrown thing is vanilla's
//! `ThrowableProjectile.tick`: gravity, then drag, then the way there, which ends at the first
//! block or entity on it. An arrow is `AbstractArrow.tick`: the way first, then drag and gravity,
//! and it stays in the block that it hits. The recordings in `tests/vanilla/projectiles` hold
//! both to vanilla, tick for tick.

use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::struck::{Hit, Struck};

/// The numbers of one kind of flight.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Numbers {
    /// The width and height.
    size: f64,
    gravity: f64,
    /// Drag in water; a float in vanilla, as the drag in air is.
    water: f32,
    /// Moves before it slows and falls, and sticks in blocks.
    arrow: bool,
    /// Drops back from an entity that it hits, and flies on.
    rebounds: bool,
}

const THROWN: Numbers = Numbers {
    size: 0.25,
    gravity: 0.03,
    water: 0.8,
    arrow: false,
    rebounds: false,
};
const ARROW: Numbers = Numbers {
    size: 0.5,
    gravity: 0.05,
    water: 0.6,
    arrow: true,
    rebounds: false,
};
/// A thrown potion falls faster than other thrown things.
const POTION: Numbers = Numbers {
    gravity: 0.05,
    ..THROWN
};
/// A trident is an arrow that water hardly slows.
const TRIDENT: Numbers = Numbers {
    water: 0.99,
    rebounds: true,
    ..ARROW
};
const AIR: f32 = 0.99;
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
    /// Ticks that it has flown.
    pub ticks: u32,
    /// It is an arrow that sticks in a block.
    pub stuck: bool,
    wet: bool,
    numbers: Numbers,
}

impl Flight {
    /// A thing that was just thrown.
    #[must_use]
    pub const fn thrown(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, THROWN)
    }

    /// A splash or lingering potion that was just thrown.
    #[must_use]
    pub const fn potion(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, POTION)
    }

    /// An arrow that was just shot.
    #[must_use]
    pub const fn arrow(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, ARROW)
    }

    /// A thrown trident.
    #[must_use]
    pub const fn trident(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self::of(position, velocity, TRIDENT)
    }

    const fn of(position: [f64; 3], velocity: [f64; 3], numbers: Numbers) -> Self {
        Self {
            position,
            velocity,
            ticks: 0,
            stuck: false,
            wet: false,
            numbers,
        }
    }

    /// Whether it sticks in blocks, as arrows and tridents do.
    #[must_use]
    pub const fn is_arrow(&self) -> bool {
        self.numbers.arrow
    }

    /// The box of the thing where it is.
    #[must_use]
    pub fn body(&self) -> Aabb {
        Aabb::of_entity(self.position, self.numbers.size, self.numbers.size)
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
        let Numbers {
            gravity,
            water,
            arrow,
            ..
        } = self.numbers;
        let drag = f64::from(if self.wet { water } else { AIR });
        if !arrow {
            self.velocity[1] -= gravity;
            self.velocity = self.velocity.map(|v| v * drag);
        }
        let from = self.position;
        // An arrow goes the way of its velocity before the water slows it.
        let mut to = add(from, self.velocity);
        if arrow && self.wet {
            self.velocity = self.velocity.map(|v| v * drag);
        }
        let mut hit = None;
        if let Some(point) = physics.clip(blocks, from, to) {
            to = point;
            hit = Some(Hit::Block(Struck::at(from, point)));
        }
        // An entity before the block is hit instead.
        if let Some((t, index)) = self.entity_on_way(blocks, physics, from, to, targets) {
            to = along(from, to, t);
            hit = Some(Hit::Entity(index));
        }
        self.position = to;
        if arrow {
            self.after_move(hit);
        }
        self.wet = physics.wet(blocks, self.body());
        hit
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
    fn entity_on_way(
        &self,
        blocks: &dyn BlockReader,
        physics: &dyn Physics,
        from: [f64; 3],
        to: [f64; 3],
        targets: &[Aabb],
    ) -> Option<(f64, usize)> {
        let margin = f64::from(self.margin());
        // A trident looks for an entity as a thrown thing does.
        let as_arrow = self.numbers.arrow && !self.numbers.rebounds;
        let mut nearest = None;
        for (index, target) in targets.iter().enumerate() {
            let limit = nearest.map_or(1.0, |(t, _)| t);
            // An arrow that only grazes the grown box needs a clear way to the middle.
            let own = as_arrow.then(|| target.entered(from, to, limit)).flatten();
            let found = own.or_else(|| {
                let t = target.shrunk(-margin).entered(from, to, limit)?;
                let middle = [0, 1, 2].map(|a| {
                    let ends = target.min.get(a).zip(target.max.get(a));
                    ends.map_or(0.0, |(min, max)| f64::midpoint(*min, *max))
                });
                let hidden = as_arrow && physics.clip(blocks, along(from, to, t), middle).is_some();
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

fn add([x, y, z]: [f64; 3], [dx, dy, dz]: [f64; 3]) -> [f64; 3] {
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
