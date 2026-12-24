//! The flight of a thrown thing in one tick, as vanilla's `ThrowableProjectile.tick`: gravity,
//! then drag, then the way there, which ends at the first block or entity on it. The recordings
//! in `tests/vanilla/projectiles` hold it to vanilla, tick for tick.

use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

/// The width and height of a thrown thing.
pub const SIZE: f64 = 0.25;
/// Vanilla's gravity, air drag (a float) and water drag (a float).
const GRAVITY: f64 = 0.03;
const AIR: f32 = 0.99;
const WATER: f32 = 0.8;
/// The most that an entity's box grows for a hit, reached in this many ticks after the
/// second.
const MARGIN: f32 = 0.3;
const MARGIN_TICKS: f32 = 20.0;

/// Where a thrown thing is and how it moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    /// The middle of its feet.
    pub position: [f64; 3],
    /// Blocks per tick.
    pub velocity: [f64; 3],
    /// Ticks that it has flown.
    pub ticks: u32,
    wet: bool,
}

/// What ended a flight. The flight's position is the point of the hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// A block.
    Block,
    /// The entity of this index among the targets.
    Entity(usize),
}

impl Flight {
    /// A thing that was just thrown.
    #[must_use]
    pub const fn new(position: [f64; 3], velocity: [f64; 3]) -> Self {
        Self {
            position,
            velocity,
            ticks: 0,
            wet: false,
        }
    }

    /// The box of the thing where it is.
    #[must_use]
    pub fn body(&self) -> Aabb {
        Aabb::of_entity(self.position, SIZE, SIZE)
    }

    /// Moves on by one tick among the blocks and the boxes of the entities it can hit.
    pub fn advance(
        &mut self,
        blocks: &dyn BlockReader,
        physics: &dyn Physics,
        targets: &[Aabb],
    ) -> Option<Hit> {
        self.ticks = self.ticks.saturating_add(1);
        let drag = f64::from(if self.wet { WATER } else { AIR });
        self.velocity[1] -= GRAVITY;
        self.velocity = self.velocity.map(|v| v * drag);
        let from = self.position;
        let mut to = [0, 1, 2].map(|a| {
            from.get(a).copied().unwrap_or_default()
                + self.velocity.get(a).copied().unwrap_or_default()
        });
        let mut hit = None;
        if let Some(point) = physics.clip(blocks, from, to) {
            to = point;
            hit = Some(Hit::Block);
        }
        // An entity before the block is hit instead.
        let margin = f64::from(self.margin());
        let mut nearest = None;
        for (index, target) in targets.iter().enumerate() {
            let grown = target.shrunk(-margin);
            let limit = nearest.map_or(1.0, |(t, _)| t);
            if let Some(t) = grown.entered(from, to, limit) {
                nearest = Some((t, index));
            }
        }
        if let Some((t, index)) = nearest {
            to = [0, 1, 2].map(|a| {
                let start = from.get(a).copied().unwrap_or_default();
                start + t * (to.get(a).copied().unwrap_or_default() - start)
            });
            hit = Some(Hit::Entity(index));
        }
        self.position = to;
        self.wet = physics.wet(blocks, self.body());
        hit
    }

    /// How far the box of an entity grows for this tick.
    #[expect(clippy::cast_precision_loss, reason = "clamped long before it matters")]
    fn margin(&self) -> f32 {
        let grown = (self.ticks.min(100) as f32 - 2.0) / MARGIN_TICKS;
        grown.clamp(0.0, MARGIN)
    }
}
