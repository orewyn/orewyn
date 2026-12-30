//! The box of an entity, as blocks that entities matter to see it.

use orewyn_shared::world::behaviour::{Pos, TouchBox};
use orewyn_shared::world::physics::Aabb;

/// An entity that reaches into a block.
#[derive(Debug, Clone, Copy)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "facts that do not rule each other out"
)]
pub(crate) struct Toucher {
    /// The corners of its box in the world.
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub living: bool,
    pub minecart: bool,
    /// The comparator signal of a minecart with slots.
    pub signal: Option<u8>,
    /// An arrow or a trident, which holds wooden buttons down.
    pub arrow: bool,
    /// Whether it stands on the ground.
    pub on_ground: bool,
}

impl Toucher {
    pub(crate) const fn arrow(body: Aabb) -> Self {
        Self {
            min: [body.min.x, body.min.y, body.min.z],
            max: [body.max.x, body.max.y, body.max.z],
            living: false,
            minecart: false,
            arrow: true,
            signal: None,
            on_ground: false,
        }
    }

    /// Whether it is on the ground of the block at `pos`: its feet above the bottom of
    /// `area`.
    pub(crate) fn stands(&self, pos: Pos, area: TouchBox) -> bool {
        self.on_ground && self.min[1] > f64::from(pos[1]) + area.min[1] && self.reaches(pos, area)
    }

    /// Whether it reaches into `area` of the block at `pos`; a touching face does not.
    pub(crate) fn reaches(&self, pos: Pos, area: TouchBox) -> bool {
        (0..3).all(|i| {
            let block = f64::from(pos[i]);
            self.min[i] < block + area.max[i] && self.max[i] > block + area.min[i]
        })
    }
}
