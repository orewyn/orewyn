//! The bees of beehives and bee nests (`host:entities/write`).

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::entities::write;
use crate::{BlockPos, Uuid, Vec3};
use alloc::string::ToString;

impl Ctx {
    /// Takes the living entity with `uuid`, such as a bee, into the hive at `hive` at the
    /// end of the tick. The `bees` of the block entity keep all its data.
    ///
    /// `min_ticks` is written as vanilla's `min_ticks_in_hive`. Nothing happens to a player
    /// or to one that carries a rider, where there is no hive, or in a hive that holds 64.
    /// Turn `vanilla:hives` off to run hives alone. Needs `host:entities/write`.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn take(ctx: &mut Ctx, world: WorldHandle, bees: &[Entity]) -> Result<(), Error> {
    ///     for bee in bees {
    ///         ctx.take_into_hive(world, [0, 64, 0], bee.uuid.parse()?, 600)?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = take;
    /// ```
    ///
    /// # Errors
    ///
    /// When the world handle is stale or the plugin caused too many
    /// changes in this tick.
    pub fn take_into_hive(
        &mut self,
        world: WorldHandle,
        hive: impl Into<BlockPos>,
        uuid: Uuid,
        min_ticks: u32,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = hive.into();
        Ok(write::take_into_hive(
            world.to_wit(),
            x,
            y,
            z,
            &uuid.to_string(),
            min_ticks,
        )?)
    }

    /// Lets the bee at `index` of the `bees` of the hive at `hive` out at `to`, at the end
    /// of the tick. It has the data that it went in with and a new UUID.
    ///
    /// With `delivered`, it comes out without its nectar. The honey is yours to add. Calls
    /// apply in order. Each one sees the list without the bees let out before it. Needs
    /// `host:entities/write`.
    ///
    /// # Errors
    ///
    /// When a value of `to` is not finite, the world handle is stale or the plugin caused
    /// too many changes in this tick.
    pub fn release_from_hive(
        &mut self,
        world: WorldHandle,
        hive: impl Into<BlockPos>,
        index: u32,
        to: impl Into<Vec3>,
        delivered: bool,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = hive.into();
        let to = to.into();
        Ok(write::release_from_hive(
            world.to_wit(),
            x,
            y,
            z,
            index,
            to.x,
            to.y,
            to.z,
            delivered,
        )?)
    }
}
