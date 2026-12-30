//! Finding structures (`host:structures/query`), as `/locate structure` does, and reading
//! those that structure blocks saved (`host:structures/saved`, [`saved`]). Both need the
//! permission `host:structures/read` and a world-aware plugin world.
//!
//! A search can cost tens of milliseconds, so it runs beside the tick. The call returns a
//! [`Ticket`](crate::Ticket), and the answer arrives in a later tick at `#[orewyn::located]`. A plugin has at
//! most 4 searches open. It answers for chunks that were never generated, and loads none.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn search(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     ctx.locate_structure(world, "minecraft:stronghold", [0, 64, 0], 100)?;
//!     Ok(())
//! }
//!
//! fn found(ctx: &mut Ctx, reply: &Answer<Option<BlockPos>>) {
//!     if let Ok(Some(BlockPos { x, z, .. })) = reply.result {
//!         ctx.info(format!("search {}: {x} {z}", reply.ticket.0));
//!     }
//! }
//! # let _ = (search, found);
//! ```

use orewyn_shared::world::structures::decode_located;
#[cfg(orewyn_worlds)]
pub use read::saved;

use crate::BlockPos;
use crate::answer::Answer;
use crate::error::Error;

pub(crate) const SENDER: &str = "host:structures";

/// The result is the position of the nearest start. It is `None` when there is none in reach or
/// the world has structures off. An error says why the search failed, such as a structure that
/// does not exist. Vanilla reports y as 0 for most structures, so take the height of the column
/// yourself.
pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Answer<Option<BlockPos>> {
    let result = match decode_located(bytes) {
        Some(answer) => answer.map(|at| at.map(BlockPos::from)).map_err(Error::from),
        None => Err(Error::new(
            "the answer of the structure search is not valid",
        )),
    };
    Answer::new(ticket, result)
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use crate::BlockPos;
    use crate::answer::Ticket;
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

        /// Asks for the nearest structure as `/locate structure` does. `structure` is an ID,
        /// or a tag with `#` such as `"#minecraft:village"`. The answer says the ID of the
        /// structure that it found. It arrives at `#[orewyn::located_nearest]`. A plugin has
        /// at most 4 searches open.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the world has no generator or the position is out of
        /// range. Also when 4 searches are open or the permission is missing.
        pub fn find_structure(
            &mut self,
            world: WorldHandle,
            structure: &str,
            from: impl Into<BlockPos>,
        ) -> Result<Ticket, Error> {
            let from: BlockPos = from.into();
            let from: Vec<u8> = <[i32; 3]>::from(from)
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            Ok(Ticket(query::find(world.to_wit(), structure, &from)?))
        }
    }
}

#[cfg(orewyn_worlds)]
mod read {
    use alloc::vec::Vec;

    use crate::error::Error;
    use crate::world::host::structures::saved as files;

    /// The bytes that the host gives in one answer.
    const PART: usize = 1 << 20;

    /// The structure file that a structure block saved as `id`, such as `acme:house`, or
    /// `None` if no block saved it. Read it with
    /// [`Structure::read`](crate::structure_file::Structure::read) and place it with
    /// [`Ctx::place`](crate::Ctx). It needs no [`Ctx`](crate::Ctx), so a world generator and
    /// a job call it too.
    ///
    /// ```
    /// use orewyn::prelude::*;
    /// use orewyn::structures;
    ///
    /// fn house() -> Result<Option<Vec<u8>>, Error> {
    ///     structures::saved("acme:house")
    /// }
    /// # let _ = house;
    /// ```
    ///
    /// # Errors
    ///
    /// When the file cannot be read or is too long, and when the permission is missing.
    pub fn saved(id: &str) -> Result<Option<Vec<u8>>, Error> {
        let mut whole = Vec::new();
        loop {
            let part = files::read(id, whole.len() as u64).map_err(Error::new)?;
            whole.extend_from_slice(&part);
            if part.len() < PART {
                return Ok((!whole.is_empty()).then_some(whole));
            }
        }
    }
}
