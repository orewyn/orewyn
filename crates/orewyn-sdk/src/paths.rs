//! Finding paths for mobs (`host:paths/query`), with vanilla's node costs. Needs the
//! permission `host:paths/find` and a world-aware plugin world.
//!
//! Ask for the paths of all mobs in one call: it returns a [`Ticket`], and the searches
//! run beside your handlers, under a limit of work for each tick. The answers arrive in
//! later ticks at `#[orewyn::pathed]`, one call possibly in several parts. A plugin has
//! at most [`MAX_WAITING_PATHS`] queries waiting; a call that would pass it takes none
//! and fails with an error that [`is_busy`]: ask again later.
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::paths::{PathMode, PathQuery, Pathed};
//!
//! fn chase(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     let zombie = PathQuery::new(1, PathMode::Walk, [0.5, 64.0, 0.5], 0.6, 1.95, [8, 64, 0]);
//!     ctx.find_paths(world, &[zombie])?;
//!     Ok(())
//! }
//!
//! fn found(ctx: &mut Ctx, reply: &Pathed) {
//!     for answer in &reply.answers {
//!         if let Some(path) = &answer.path {
//!             ctx.info(format!("mob {}: {} steps", answer.id, path.nodes.len()));
//!         }
//!     }
//! }
//! # let _ = (chase, found);
//! ```

use alloc::vec::Vec;

use orewyn_shared::world::db;
pub use orewyn_shared::world::paths::{
    FoundPath, MAX_WAITING_PATHS, PathAnswer, PathMode, PathQuery,
};

pub use crate::db::Ticket;
use crate::error::Error;

pub(crate) const SENDER: &str = "host:paths";

/// Answers to queries of one call.
#[derive(Debug, Clone, PartialEq)]
pub struct Pathed {
    /// The ticket that [`crate::Ctx::find_paths`] returned.
    pub ticket: Ticket,
    /// The answers that are ready, each with the number of its query.
    pub answers: Vec<PathAnswer>,
}

/// Whether a call was refused because too many queries of the plugin wait.
#[must_use]
pub fn is_busy(error: &Error) -> bool {
    alloc::format!("{error}").starts_with(orewyn_shared::world::paths::BUSY)
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Option<Pathed> {
    Some(Pathed {
        ticket: Ticket(ticket),
        answers: db::decode(bytes)?,
    })
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use orewyn_shared::world::db;

    use super::{PathQuery, Ticket};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::paths::query;

    impl Ctx {
        /// Asks for many paths in a world at once. A path leads to any one of the targets
        /// of its query and may stop short of them ([`crate::paths::FoundPath::reached`]).
        ///
        /// # Errors
        ///
        /// When the handle is stale, a query has numbers that no mob has, too many queries
        /// wait ([`crate::paths::is_busy`]) or the permission is missing.
        pub fn find_paths(
            &mut self,
            world: WorldHandle,
            queries: &[PathQuery],
        ) -> Result<Ticket, Error> {
            let bytes = db::encode(&Vec::from(queries));
            Ok(Ticket(query::find(world.to_wit(), &bytes)?))
        }
    }
}
