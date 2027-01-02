//! Which entities press a block, as a pressure plate reads them.

use orewyn_shared::world::packed;

use super::level::Level;
use crate::error::Error;
use crate::world::host::blocks::level as host;
use crate::{BlockPos, Vec3};

pub use orewyn_shared::world::behaviour::Pressing;

const fn to_wit(which: Pressing) -> host::Pressing {
    match which {
        Pressing::All => host::Pressing::All,
        Pressing::Living => host::Pressing::Living,
        Pressing::Arrows => host::Pressing::Arrows,
        Pressing::Minecarts => host::Pressing::Minecarts,
        Pressing::Standing => host::Pressing::Standing,
    }
}

impl Level<'_> {
    /// How many entities press the block at `at`. These reach into the box from `min` to
    /// `max`, in blocks from the lowest corner of the block. A pressure plate asks for
    /// `[0.0625, 0.0, 0.0625]` to `[0.9375, 0.25, 0.9375]`.
    ///
    /// Only a block that the plugin claims with `entity-contact` has entities to count. Ask
    /// in that hook, or in a scheduled tick of the block. For another block the answer is 0.
    ///
    /// It counts players who are no spectators, mobs but bats, items, experience orbs,
    /// minecarts, falling blocks and arrows. One that passed through the block within the
    /// tick counts too, but not on a pressure plate, a button or a detector rail.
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
        Ok(host::entities_on(world, at, to_wit(which), min, max)?)
    }
}
