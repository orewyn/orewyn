//! `orewyn:physics/api`: how a box moves through the blocks
//! ([ADR 0198](../../../docs/adr/0198-collision-shapes-and-vanilla-physics.md)).

mod mover;

pub use mover::{Build, Drive, Keys, Mover, Pose};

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
    /// The motion that `body` makes when it tries to move by `motion`: the
    /// blocks stop it, and on the ground it steps up at most `step`.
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

    /// Whether the straight line from `from` to `to` meets the collision shape of a
    /// block: what takes away a mob's line of sight.
    fn clips(&self, blocks: &dyn BlockReader, from: [f64; 3], to: [f64; 3]) -> bool;

    /// Whether the block state holds water.
    fn is_water(&self, state: u32) -> bool;
}
