//! Claims of points of interest: beds, job blocks and bells that one mob holds.

use crate::answer::Answer;
use crate::error::Error;

pub(crate) const CLAIMS: &str = "host:blocks/claims";

/// The result is whether the mob holds the point.
pub(crate) fn claimed(ticket: u64, bytes: &[u8]) -> Answer<bool> {
    let result = match bytes {
        [held @ (0 | 1)] => Ok(*held == 1),
        _ => Err(Error::new("the answer of the claim is not valid")),
    };
    Answer::new(ticket, result)
}

#[cfg(orewyn_worlds)]
mod calls {
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::blocks::write;
    use crate::{BlockPos, Uuid};
    use alloc::string::ToString;

    impl Ctx {
        /// Takes the point of interest at `at` for the mob with the UUID `mob`. Such a point
        /// is the head of a bed, a job block or a bell, and no other mob takes it then. The
        /// answer arrives in the next tick at `#[orewyn::point_claimed]`. It is `false` when
        /// another mob holds the point or it cannot be taken. The mob keeps it over restarts.
        /// It ends with [`Ctx::release_point`], with the block or with the mob.
        ///
        /// # Errors
        ///
        /// When the world handle is stale, a limit is passed or the
        /// permission `host:blocks/write` is missing.
        pub fn claim_point(
            &mut self,
            world: WorldHandle,
            mob: Uuid,
            at: impl Into<BlockPos>,
        ) -> Result<Ticket, Error> {
            let BlockPos { x, y, z } = at.into();
            let ticket = write::claim_point(world.to_wit(), &mob.to_string(), x, y, z)?;
            Ok(Ticket(ticket))
        }

        /// Gives back the point at `at` that the mob holds, at the end of the tick.
        ///
        /// # Errors
        ///
        /// As [`Ctx::claim_point`].
        pub fn release_point(
            &mut self,
            world: WorldHandle,
            mob: Uuid,
            at: impl Into<BlockPos>,
        ) -> Result<(), Error> {
            let BlockPos { x, y, z } = at.into();
            Ok(write::release_point(
                world.to_wit(),
                &mob.to_string(),
                x,
                y,
                z,
            )?)
        }
    }
}
