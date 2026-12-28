//! Who rides what (`host:entities/any`).

use alloc::string::ToString;

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::entities::any;

impl Ctx {
    /// Puts the player or entity `rider` on the player or entity `vehicle` at the end of the
    /// tick, and clients draw it there. What rides something else gets off that first.
    ///
    /// Nothing happens when nobody has one of the UUIDs, or the two are in different worlds. Nor
    /// when the vehicle is the rider or rides it, or one of them is dead or a spectator.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn carry(ctx: &mut Ctx, rider: &Entity, vehicle: &Entity) -> Result<(), Error> {
    ///     ctx.mount_any(rider.uuid, vehicle.uuid)
    /// }
    /// # let _ = carry;
    /// ```
    ///
    /// # Errors
    ///
    /// When the instance refuses the call.
    pub fn mount_any(&mut self, rider: Uuid, vehicle: Uuid) -> Result<(), Error> {
        Ok(any::mount(&rider.to_string(), &vehicle.to_string())?)
    }

    /// Takes a player or an entity off what it rides. Nothing happens when it rides nothing.
    ///
    /// # Errors
    ///
    /// When the instance refuses the call.
    pub fn dismount_any(&mut self, rider: Uuid) -> Result<(), Error> {
        Ok(any::dismount(&rider.to_string())?)
    }
}
