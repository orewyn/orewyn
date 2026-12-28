//! What a plugin makes that the core runs: loose items, experience orbs, primed TNT,
//! projectiles, falling blocks and minecarts. Each is vanilla's from then on and is saved with the world, except a
//! firework rocket. They appear at the end of the tick, where a chunk is loaded.

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::{PlayerHandle, WorldHandle};
use crate::items::{Item, pack};
use crate::world::host::blocks::write as blocks;
use crate::world::host::entities::write;
use crate::{BlockPos, Vec3};

fn packed(item: &Item) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    pack(&mut bytes, 0, Some(item))?;
    Ok(bytes)
}

impl Ctx {
    /// Drops an item with a velocity in blocks per tick. Players pick it up after `delay`
    /// ticks. Needs `host:entities/write`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn reward(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     let key = Item::new("trial_key");
    ///     ctx.spawn_item(world, [0.5, 65.0, 0.5], [0.0, 0.2, 0.0], &key, 10)
    /// }
    /// # let _ = reward;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, the item does not read or a value is out of range. Also when
    /// the permission is missing or the plugin asked for too much in this tick.
    pub fn spawn_item(
        &mut self,
        world: WorldHandle,
        position: impl Into<Vec3>,
        velocity: impl Into<Vec3>,
        item: &Item,
        delay: u32,
    ) -> Result<(), Error> {
        let (at, way) = (position.into(), velocity.into());
        let item = packed(item)?;
        let world = world.to_wit();
        Ok(write::spawn_item(
            world, &item, at.x, at.y, at.z, way.x, way.y, way.z, delay,
        )?)
    }

    /// Drops `points` of experience at `position` as orbs, which scatter and go to the
    /// players near them. At most 32767 in one call. Needs `host:entities/write`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn reward(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     ctx.spawn_experience(world, [0.5, 65.0, 0.5], 12)
    /// }
    /// # let _ = reward;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale or a value is out of range. Also when the permission is
    /// missing or the plugin asked for too much in this tick.
    pub fn spawn_experience(
        &mut self,
        world: WorldHandle,
        position: impl Into<Vec3>,
        points: u32,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = position.into();
        Ok(write::spawn_experience(world.to_wit(), points, x, y, z)?)
    }

    /// Primes TNT in the block at `block`, which explodes after `fuse` ticks. Vanilla's
    /// has 80. `by` is who is to blame. Needs `host:blocks/write`.
    ///
    /// # Errors
    ///
    /// When a handle is stale, the permission is missing or the plugin asked for too much in
    /// this tick.
    pub fn spawn_tnt(
        &mut self,
        world: WorldHandle,
        block: impl Into<BlockPos>,
        fuse: u16,
        by: Option<PlayerHandle>,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = block.into();
        let by = by.map(PlayerHandle::to_wit);
        Ok(blocks::spawn_tnt(world.to_wit(), x, y, z, fuse, by)?)
    }

    /// Shoots what `item` is at a velocity in blocks per tick. It can be an arrow, a
    /// snowball, an egg or a thrown potion. It can also be a bottle o' enchanting, a wind
    /// charge, a firework rocket or a fire charge. It hits and hurts as vanilla's. `by` is who shot it. Needs
    /// `host:entities/write`.
    ///
    /// # Errors
    ///
    /// As [`Ctx::spawn_item`], and when the item shoots nothing.
    pub fn spawn_projectile(
        &mut self,
        world: WorldHandle,
        position: impl Into<Vec3>,
        velocity: impl Into<Vec3>,
        item: &Item,
        by: Option<PlayerHandle>,
    ) -> Result<(), Error> {
        let (at, way) = (position.into(), velocity.into());
        let item = packed(item)?;
        let by = by.map(PlayerHandle::to_wit);
        let world = world.to_wit();
        Ok(write::spawn_projectile(
            world, &item, at.x, at.y, at.z, way.x, way.y, way.z, by,
        )?)
    }

    /// Lets a block of the state `state` fall from `block`. The block that is there stays.
    /// Needs `host:blocks/write`.
    ///
    /// # Errors
    ///
    /// As [`Ctx::spawn_tnt`].
    pub fn spawn_falling_block(
        &mut self,
        world: WorldHandle,
        block: impl Into<BlockPos>,
        state: u32,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = block.into();
        Ok(blocks::spawn_falling_block(world.to_wit(), x, y, z, state)?)
    }

    /// Puts a minecart at rest at `position`. `kind` is `minecart`, `chest_minecart`,
    /// `hopper_minecart`, `furnace_minecart` or `tnt_minecart`. Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// As [`Ctx::spawn_tnt`], and when `kind` is no minecart or a value is not finite.
    pub fn spawn_minecart(
        &mut self,
        world: WorldHandle,
        kind: &str,
        position: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = position.into();
        Ok(write::spawn_minecart(world.to_wit(), kind, x, y, z)?)
    }
}
