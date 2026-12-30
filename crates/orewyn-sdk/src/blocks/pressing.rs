//! Which entities press a block, as a pressure plate reads them.

use orewyn_shared::world::packed;

use super::level::Level;
use crate::error::Error;
use crate::world::host::blocks::level as host;
use crate::{BlockPos, Vec3};

/// Which entities [`Level::entities_on`](Level::entities_on) counts.
// closed: these are the values of the WIT `pressing` of `host:blocks/level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressing {
    /// Every entity.
    All,
    /// Living entities only.
    Living,
    /// Arrows and tridents only.
    Arrows,
    /// Minecarts only.
    Minecarts,
    /// Entities on the ground, with their feet above the bottom of the box.
    Standing,
}

impl Pressing {
    const fn to_wit(self) -> host::Pressing {
        match self {
            Self::All => host::Pressing::All,
            Self::Living => host::Pressing::Living,
            Self::Arrows => host::Pressing::Arrows,
            Self::Minecarts => host::Pressing::Minecarts,
            Self::Standing => host::Pressing::Standing,
        }
    }
}

impl Level<'_> {
    /// How many entities press the block at `at`: those that reach into the box from `min`
    /// to `max`, in blocks from the lowest corner of the block. A pressure plate asks for
    /// `[0.0625, 0.0, 0.0625]` to `[0.9375, 0.25, 0.9375]`.
    ///
    /// Only a block that the plugin claims with `entity-contact` has entities to count. Ask
    /// in that hook, or in a scheduled tick of the block. For another block the answer is 0.
    ///
    /// It counts players who are no spectators, mobs but bats, items, experience orbs,
    /// minecarts, falling blocks and arrows.
    ///
    /// ```ignore
    /// let on = level.entities_on(at, Pressing::All, [0.0625, 0.0, 0.0625], [0.9375, 0.25, 0.9375])?;
    /// ```
    ///
    /// # Errors
    ///
    /// Without the permission `host:entities/read`.
    pub fn entities_on(
        &mut self,
        at: BlockPos,
        which: Pressing,
        min: impl Into<Vec3>,
        max: impl Into<Vec3>,
    ) -> Result<u32, Error> {
        let (min, max) = (min.into(), max.into());
        let (min, max) = ((min.x, min.y, min.z), (max.x, max.y, max.z));
        let world = self.world.to_wit();
        let at = packed::block(at);
        Ok(host::entities_on(world, at, which.to_wit(), min, max)?)
    }
}
