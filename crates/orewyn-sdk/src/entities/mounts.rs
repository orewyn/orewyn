//! Who rides what (`host:entities/any`).

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::entities::any;
use alloc::borrow::ToOwned;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

impl Ctx {
    /// Puts `rider` on `vehicle` at the end of the tick, and clients draw it there. Each is a
    /// player or an entity, also a minecart, a boat or a placed entity such as an armour stand.
    /// What rides something else gets off that first. A selector gives the UUID of each, and
    /// [`Placed::uuid`](super::Placed::uuid) written as 32 hex digits is one too.
    ///
    /// Nothing happens when nothing has one of the UUIDs, or the two are in different worlds. Nor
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

    /// The world of a player or an entity, what it rides and who rides it, from the last
    /// tick. It is `None` when nobody has the UUID. Follow `vehicle` to see what is below
    /// it, and `riders` to see what is above.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn is_riding(ctx: &mut Ctx, who: &Entity) -> Result<bool, Error> {
    ///     Ok(ctx.riding_any(who.uuid)?.is_some_and(|s| s.vehicle.is_some()))
    /// }
    /// # let _ = is_riding;
    /// ```
    ///
    /// # Errors
    ///
    /// When the host refuses the call.
    pub fn riding_any(&self, uuid: Uuid) -> Result<Option<Seating>, Error> {
        Ok(Seating::from_text(&any::riding(&uuid.to_string())?))
    }
}

/// Where a player or an entity is, what it rides and who rides it ([`Ctx::riding_any`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seating {
    /// The ID of its world, such as `orewyn:world`.
    pub world: String,
    /// The UUID of what it rides. It is `None` on foot.
    pub vehicle: Option<Uuid>,
    /// The UUIDs of its riders, in seat order.
    pub riders: Vec<Uuid>,
}

impl Seating {
    /// `None` for the empty text of a UUID that nobody has.
    fn from_text(text: &str) -> Option<Self> {
        let of = |key: &str| {
            text.lines()
                .filter_map(|l| l.split_once('='))
                .find_map(|(k, v)| (k == key).then_some(v))
        };
        let riders = of("riders").into_iter().flat_map(|all| all.split(','));
        Some(Self {
            world: of("world")?.to_owned(),
            vehicle: of("vehicle").and_then(|v| v.parse().ok()),
            riders: riders.filter_map(|r| r.parse().ok()).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Seating, Uuid};

    #[test]
    fn the_text_of_the_host_reads_as_a_seating() {
        let id = "00000000-0000-0000-0000-000000000001";
        let text = alloc::format!("world=a:b\nvehicle={id}\nriders={id},{id}");
        let seating = Seating::from_text(&text).map(|s| (s.world, s.vehicle, s.riders.len()));
        assert_eq!(seating, Some(("a:b".into(), Some(Uuid(1)), 2)));
        let alone = Seating::from_text("world=a:b").map(|s| s.riders.len());
        assert_eq!(alone, Some(0));
        assert_eq!(Seating::from_text(""), None);
    }
}
