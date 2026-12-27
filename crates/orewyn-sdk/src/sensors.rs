//! What mobs see around them (`host:sensors/query`), as vanilla's sensors of living
//! entities and players do. Needs the permission `host:sensors/read` and a world-aware
//! plugin world.
//!
//! Ask about all mobs in one call: it returns a [`Ticket`], and the answers arrive in the
//! next tick at `#[orewyn::sensed]`. A mob is an entity that the plugin spawned. Vanilla's
//! sensors run every 20 ticks, so a mob need not ask more often.
//!
//! ```rust,ignore
//! use orewyn::sensors::{SenseQuery, Sensing};
//!
//! fn look(ctx: &mut orewyn::Ctx, world: orewyn::WorldHandle) -> Result<(), orewyn::Error> {
//!     ctx.sense(world, &[SenseQuery::new(1, 7)])?;
//!     Ok(())
//! }
//!
//! fn sensed(reply: &Sensing) {
//!     for answer in &reply.answers {
//!         if let Some(senses) = &answer.senses {
//!             let _player = senses.nearest_attackable_player();
//!         }
//!     }
//! }
//! ```

use alloc::vec::Vec;

use orewyn_shared::world::db;
pub use orewyn_shared::world::sensors::{
    MAX_SENSE_QUERIES, MAX_SENSE_RANGE, MAX_SENSED, SenseAnswer, SenseQuery, Sensed, Senses,
};

pub use crate::db::Ticket;
use crate::error::Error;

/// The sender of the answers.
pub(crate) const SENDER: &str = "host:sensors";

/// The answers of one call.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensing {
    /// The ticket that [`crate::Ctx::sense`] returned.
    pub ticket: Ticket,
    /// One answer for each query, with its number.
    pub answers: Vec<SenseAnswer>,
}

/// Whether a call was refused because the plugin asked about too many mobs in this tick.
#[must_use]
pub fn is_busy(error: &Error) -> bool {
    alloc::format!("{error}").starts_with(orewyn_shared::world::sensors::BUSY)
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Option<Sensing> {
    Some(Sensing {
        ticket: Ticket(ticket),
        answers: db::decode(bytes)?,
    })
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use orewyn_shared::world::db;

    use super::{SenseQuery, Ticket};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::sensors::query;

    impl Ctx {
        /// Asks what many mobs of a world see, in one call.
        ///
        /// # Errors
        ///
        /// When the handle is stale or a follow range is not one that a mob has. Also when too many
        /// mobs were asked about in this tick ([`crate::sensors::is_busy`]) or the permission is
        /// missing.
        pub fn sense(
            &mut self,
            world: WorldHandle,
            queries: &[SenseQuery],
        ) -> Result<Ticket, Error> {
            let bytes = db::encode(&Vec::from(queries));
            Ok(Ticket(query::sense(world.to_wit(), &bytes)?))
        }
    }
}
