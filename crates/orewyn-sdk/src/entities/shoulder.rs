//! Parrots on the shoulders of players (`host:entities/write`, `host:players/state`).

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::{PlayerHandle, WorldHandle};
use crate::nbt_data::Compound;
use crate::world::host::entities::write;
use crate::world::host::players::state;
use crate::{Uuid, Vec3};
use alloc::string::ToString;
use orewyn_shared::world::tag::binary;

/// Which shoulder of a player.
// closed: a player has two
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shoulder {
    /// The player's left one.
    Left,
    /// The player's right one.
    Right,
}

impl Ctx {
    /// Puts the parrot with `uuid` of `world` onto a shoulder of a player in that world, at
    /// the end of the tick.
    ///
    /// The parrot leaves the world. The player is saved with all its data, and clients see
    /// it on the shoulder. Nothing happens to another type, to a parrot that rides or
    /// carries, or where the shoulder is taken. Needs `host:entities/write`.
    ///
    /// ```
    /// use orewyn::entities::Shoulder;
    /// use orewyn::Uuid;
    /// use orewyn::prelude::*;
    ///
    /// fn land(ctx: &mut Ctx, world: WorldHandle, player: PlayerHandle, parrot: Uuid) -> Result<(), Error> {
    ///     if ctx.shoulder(player, Shoulder::Left)?.is_none() {
    ///         ctx.move_to_shoulder(world, parrot, player, Shoulder::Left)?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = land;
    /// ```
    ///
    /// # Errors
    ///
    /// When a handle is stale or the plugin caused too many changes in this tick.
    pub fn move_to_shoulder(
        &mut self,
        world: WorldHandle,
        uuid: Uuid,
        player: PlayerHandle,
        side: Shoulder,
    ) -> Result<(), Error> {
        Ok(write::move_to_shoulder(
            world.to_wit(),
            &uuid.to_string(),
            player.to_wit(),
            side == Shoulder::Left,
        )?)
    }

    /// Brings what sits on a shoulder of a player back into `world` at `to`, at the end of
    /// the tick.
    ///
    /// It is the same entity, with its UUID, variant, owner and other data. Nothing happens
    /// where the shoulder is empty or the player is not in `world`. Needs
    /// `host:entities/write`.
    ///
    /// # Errors
    ///
    /// When a value of `to` is not finite, a handle is stale or the plugin caused too many
    /// changes in this tick.
    pub fn take_off_shoulder(
        &mut self,
        world: WorldHandle,
        player: PlayerHandle,
        side: Shoulder,
        to: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let to = to.into();
        Ok(write::take_off_shoulder(
            world.to_wit(),
            player.to_wit(),
            side == Shoulder::Left,
            to.x,
            to.y,
            to.z,
        )?)
    }

    /// What sits on a shoulder of a player, as the last tick left it.
    ///
    /// It is the data of the entity, with its `id`, `UUID` and for a parrot its `Variant`.
    /// Needs `host:players/state`.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the permission is missing or the data does not read.
    pub fn shoulder(
        &self,
        player: PlayerHandle,
        side: Shoulder,
    ) -> Result<Option<Compound>, Error> {
        let bytes = state::shoulder(player.to_wit(), side == Shoulder::Left)?;
        let read = |b: alloc::vec::Vec<u8>| binary::read(&b);
        let bad = |_| Error::new("the instance sent data that does not read");
        bytes.map(read).transpose().map_err(bad)
    }
}
