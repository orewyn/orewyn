//! Who rides what (`host:entities/any`).

use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::entities::any;

impl Ctx {
    /// Puts the player or entity `rider` on the player, entity, minecart or boat `vehicle` at
    /// the end of the tick, and clients draw it there. What rides something else gets off that
    /// first. A minecart or boat is named by its [`Placed::uuid`](super::Placed::uuid), written
    /// as 32 hex digits.
    ///
    /// Nothing happens when nothing has one of the UUIDs, or the two are in different worlds. Nor
    /// when the vehicle is the rider or rides it, or one of them is dead or a spectator.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn carry(ctx: &mut Ctx, rider: &Entity, vehicle: &Entity) -> Result<(), Error> {
    ///     ctx.mount_any(&rider.uuid, &vehicle.uuid)
    /// }
    /// # let _ = carry;
    /// ```
    ///
    /// # Errors
    ///
    /// When `rider` or `vehicle` is no UUID.
    pub fn mount_any(&mut self, rider: &str, vehicle: &str) -> Result<(), Error> {
        Ok(any::mount(rider, vehicle)?)
    }

    /// Takes a player or an entity off what it rides. Nothing happens when it rides nothing.
    ///
    /// # Errors
    ///
    /// When `rider` is no UUID.
    pub fn dismount_any(&mut self, rider: &str) -> Result<(), Error> {
        Ok(any::dismount(rider)?)
    }
}
