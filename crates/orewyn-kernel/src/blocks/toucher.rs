//! The box of an entity, as blocks that entities matter to see it.

use orewyn_shared::world::behaviour::{Pos, Pressing, TouchBox};
use orewyn_shared::world::physics::Aabb;

use super::sweeps::crosses;
use crate::kernel::chunks::WorldChunks;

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
    /// The way back to where it was, when the block heard of it because it passed through;
    /// zero for a box that is in the block.
    pub back: [f64; 3],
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
            back: [0.0; 3],
        }
    }

    /// A living entity as large as a block, with its lowest corner at `min`.
    pub(crate) fn living(min: [f64; 3], on_ground: bool) -> Self {
        Self {
            min,
            max: min.map(|v| v + 1.0),
            living: true,
            minecart: false,
            arrow: false,
            signal: None,
            on_ground,
            back: [0.0; 3],
        }
    }

    /// Whether it is on the ground of the block at `pos`: its feet above the bottom of
    /// `area`.
    pub(crate) fn stands(&self, pos: Pos, area: TouchBox) -> bool {
        self.on_ground && self.min[1] > f64::from(pos[1]) + area.min[1] && self.reaches(pos, area)
    }

    /// Whether it reaches into `area` of the block at `pos`, or did on its way; a touching
    /// face does not.
    pub(crate) fn reaches(&self, pos: Pos, area: TouchBox) -> bool {
        let block = pos.map(f64::from);
        let low = std::array::from_fn(|i| block[i] + area.min[i]);
        let high = std::array::from_fn(|i| block[i] + area.max[i]);
        crosses((self.min, self.max, self.back), (low, high))
    }
}

impl WorldChunks {
    /// How many of the entities in the block at `pos` are of `kind` and reach into `area`.
    pub(crate) fn pressing(&self, pos: Pos, area: TouchBox, kind: Pressing) -> u32 {
        let there = self.live.touching.get(&pos).into_iter().flatten();
        let there = there.chain(self.live.passed.get(&pos).into_iter().flatten());
        let count = match kind {
            Pressing::Arrows => there.filter(|t| t.arrow && t.reaches(pos, area)).count(),
            Pressing::All => there.filter(|t| t.reaches(pos, area)).count(),
            Pressing::Living => there.filter(|t| t.living && t.reaches(pos, area)).count(),
            Pressing::Minecarts => there.filter(|t| t.minecart && t.reaches(pos, area)).count(),
            Pressing::Standing => there.filter(|t| t.stands(pos, area)).count(),
        };
        u32::try_from(count).unwrap_or(u32::MAX)
    }
}
