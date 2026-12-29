//! `orewyn:physics/api`: how a box moves through the blocks
//! ([ADR-0149](../../../docs/adr/ADR-0149-collision-shapes-and-vanilla-physics.md)).

mod mover;

use crate::world::behaviour::Side;
use crate::world::rays::{BlockHit, Blocks};

pub use mover::{Aloft, BUOYANCY, Build, Drive, Keys, MoveEffects, Mover, Pose, Swim};

/// An axis-aligned box in world coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    /// The corner with the smallest x, y and z.
    pub min: [f64; 3],
    /// The corner with the largest x, y and z.
    pub max: [f64; 3],
}

impl Aabb {
    /// The box of an entity whose feet are centred on `at`.
    #[must_use]
    pub fn of_entity([x, y, z]: [f64; 3], width: f64, height: f64) -> Self {
        let half = width / 2.0;
        Self {
            min: [x - half, y, z - half],
            max: [x + half, y + height, z + half],
        }
    }

    /// The box of the block at `pos`.
    #[must_use]
    pub fn of_block(pos: [i32; 3]) -> Self {
        let min = pos.map(f64::from);
        Self {
            min,
            max: min.map(|v| v + 1.0),
        }
    }

    /// The box moved by `by`.
    #[must_use]
    pub fn moved(self, by: [f64; 3]) -> Self {
        let add = |a: [f64; 3]| [a[0] + by[0], a[1] + by[1], a[2] + by[2]];
        Self {
            min: add(self.min),
            max: add(self.max),
        }
    }

    /// The box stretched along `by`, so it covers the way there.
    #[must_use]
    pub fn expanded(mut self, by: [f64; 3]) -> Self {
        for (axis, d) in by.into_iter().enumerate() {
            let side = if d < 0.0 {
                &mut self.min
            } else {
                &mut self.max
            };
            if let Some(v) = side.get_mut(axis) {
                *v += d;
            }
        }
        self
    }

    /// Where the way from `from` to `to` first enters the box, as vanilla's `AABB.clip`. The result
    /// is the part of the way that lies before it, if the box is hit before `limit`. A way that
    /// starts inside enters nothing.
    #[must_use]
    pub fn entered(&self, from: [f64; 3], to: [f64; 3], limit: f64) -> Option<f64> {
        self.entered_by(from, to, limit).map(|(t, _)| t)
    }

    /// As [`Aabb::entered`], with the side that the way enters by.
    #[must_use]
    pub fn entered_by(&self, from: [f64; 3], to: [f64; 3], limit: f64) -> Option<(f64, Side)> {
        const SLACK: f64 = 1.0e-7;
        let [fx, fy, fz] = from;
        let [dx, dy, dz] = [to[0] - fx, to[1] - fy, to[2] - fz];
        let [[x0, y0, z0], [x1, y1, z1]] = [self.min, self.max];
        // Each axis with the two others, which must be inside the face that it crosses.
        let axes = [
            (
                [dx, dy, dz],
                [fx, fy, fz],
                [x0, y0, z0],
                [x1, y1, z1],
                [Side::West, Side::East],
            ),
            (
                [dy, dz, dx],
                [fy, fz, fx],
                [y0, z0, x0],
                [y1, z1, x1],
                [Side::Down, Side::Up],
            ),
            (
                [dz, dx, dy],
                [fz, fx, fy],
                [z0, x0, y0],
                [z1, x1, y1],
                [Side::North, Side::South],
            ),
        ];
        let mut best: Option<(f64, Side)> = None;
        for ([a, b, c], [from_a, from_b, from_c], min, max, [low, high]) in axes {
            let (face, side) = if a > SLACK {
                (min[0], low)
            } else if a < -SLACK {
                (max[0], high)
            } else {
                continue;
            };
            let t = (face - from_a) / a;
            let within = |from: f64, way: f64, axis: usize| {
                let at = from + t * way;
                min.get(axis).is_some_and(|m| m - SLACK < at)
                    && max.get(axis).is_some_and(|m| at < m + SLACK)
            };
            if t > 0.0
                && t < best.map_or(limit, |(t, _)| t)
                && within(from_b, b, 1)
                && within(from_c, c, 2)
            {
                best = Some((t, side));
            }
        }
        best
    }

    /// The box shrunk by `by` on every side.
    #[must_use]
    pub fn shrunk(self, by: f64) -> Self {
        Self {
            min: self.min.map(|v| v + by),
            max: self.max.map(|v| v - by),
        }
    }

    /// Whether the boxes share volume.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        (0..3).all(|a| self.min.get(a) < other.max.get(a) && self.max.get(a) > other.min.get(a))
    }
}

/// The blocks that physics reads. A position with no block, outside the
/// world or not loaded, is empty.
pub trait BlockReader {
    /// The block state at a position.
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32>;
}

/// `orewyn:physics/api`. It moves any box, not only a player.
pub trait Physics: Send + Sync {
    /// The motion that `body` makes when it tries to move by `motion`. The blocks stop it, and on
    /// the ground it steps up at most `step`.
    fn collide(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        motion: [f64; 3],
        step: f64,
        on_ground: bool,
    ) -> [f64; 3];

    /// Whether `body` touches no block shape.
    fn is_free(&self, blocks: &dyn BlockReader, body: Aabb) -> bool;

    /// Whether `to` touches a block shape that `from` did not.
    fn enters(&self, blocks: &dyn BlockReader, from: Aabb, to: Aabb) -> bool;

    /// Moves `body` on by one tick with the keys that are held: fluids,
    /// climbing, the blocks that change movement, gliding and flight.
    fn tick(&self, blocks: &dyn BlockReader, body: &mut Mover, keys: Keys);

    /// The collision boxes of a block state, from the corner of its block.
    fn boxes(&self, state: u32) -> &[Aabb];
    /// Moves a living entity that is no player on by one tick, steered by `drive`.
    fn live(&self, blocks: &dyn BlockReader, body: &mut Mover, drive: Drive);

    /// Whether the block state holds water.
    fn is_water(&self, state: u32) -> bool;

    /// Whether a block state is lava.
    fn is_lava(&self, state: u32) -> bool;

    /// Whether a body in a block of the state `state` climbs it: a ladder, a vine.
    fn climbable(&self, state: u32) -> bool;

    /// How high the water in the block at `pos` stands, up to 1, and whether it is a source. `None`
    /// is without water.
    fn water_height(&self, blocks: &dyn BlockReader, pos: [i32; 3]) -> Option<(f64, bool)>;

    /// Where the way from `from` to `to` first meets a block shape, as vanilla's clip of the
    /// collision shapes does. It checks the blocks that the line crosses, in order.
    fn clip(&self, blocks: &dyn BlockReader, from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]>;

    /// The first block on the way from `from` to `to` that `what` names, as vanilla's clip
    /// does.
    fn trace(
        &self,
        blocks: &dyn BlockReader,
        from: [f64; 3],
        to: [f64; 3],
        what: &Blocks,
    ) -> Option<BlockHit>;

    /// What the currents of water and lava add in one tick to the `velocity` of `body`, which
    /// is no player.
    fn current(&self, blocks: &dyn BlockReader, body: Aabb, velocity: [f64; 3]) -> [f64; 3];

    /// Whether the water reaches into `body`.
    fn wet(&self, blocks: &dyn BlockReader, body: Aabb) -> bool;
}
