//! Finding structures (`host:structures/query`), as `/locate structure` does. Needs the
//! permission `host:structures/read` and a world-aware plugin world.
//!
//! A search can cost tens of milliseconds, so it runs beside the tick. The call returns a
//! [`Ticket`], and the answer arrives in a later tick at `#[orewyn::located]`. A plugin has at
//! most 4 searches open. It answers for chunks that were never generated, and loads none.
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::structures::Located;
//!
//! fn search(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     ctx.locate_structure(world, "minecraft:stronghold", [0, 64, 0], 100)?;
//!     Ok(())
//! }
//!
//! fn found(ctx: &mut Ctx, reply: &Located) {
//!     if let Ok(Some(BlockPos { x, z, .. })) = reply.result {
//!         ctx.info(format!("search {}: {x} {z}", reply.ticket.0));
//!     }
//! }
//! # let _ = (search, found);
//! ```

use orewyn_shared::world::structures::decode_located;

use crate::BlockPos;
pub use crate::db::Ticket;
use crate::error::Error;

pub(crate) const SENDER: &str = "host:structures";

/// The answer of a search of this copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// The ticket that [`crate::Ctx::locate_structure`] returned.
    pub ticket: Ticket,
    /// The position of the nearest start. It is `None` when there is none in reach or the world
    /// has structures off. An error says why the search failed, such as a structure that does
    /// not exist. Vanilla reports y as 0 for most structures, so take the height of the column
    /// yourself.
    pub result: Result<Option<BlockPos>, Error>,
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Located {
    let result = match decode_located(bytes) {
        Some(answer) => answer.map(|at| at.map(BlockPos::from)).map_err(Error::from),
        None => Err(Error::new(
            "the answer of the structure search is not valid",
        )),
    };
    Located {
        ticket: Ticket(ticket),
        result,
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::Ticket;
    use crate::BlockPos;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::structures::query;

    impl Ctx {
        /// Asks for the nearest start of `structure`, such as `minecraft:village_plains`,
        /// from a position. It searches `radius` placement cells in each direction, at most
        /// 100, the radius of `/locate`. Strongholds ignore the radius. Each village type is its own
        /// structure, so ask for each one that counts.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the world has no generator, or the radius or position is out
        /// of range. Also when 4 searches are open or the permission is missing.
        pub fn locate_structure(
            &mut self,
            world: WorldHandle,
            structure: &str,
            from: impl Into<BlockPos>,
            radius: u32,
        ) -> Result<Ticket, Error> {
            let from: BlockPos = from.into();
            let from: Vec<u8> = <[i32; 3]>::from(from)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            Ok(Ticket(query::nearest(
                world.to_wit(),
                structure,
                &from,
                radius,
            )?))
        }
    }
}
