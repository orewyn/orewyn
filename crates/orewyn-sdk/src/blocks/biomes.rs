//! The biomes that a world's generator puts at positions (`host:blocks/read`), also where
//! nothing was generated.

use alloc::vec::Vec;

use orewyn_shared::world::codec::decode_biomes_answer;

use crate::answer::Answer;
use crate::error::Error;

pub(crate) const BIOMES: &str = "host:blocks/biomes";

/// One biome ID for each position, in their order. An error says why there are none, such
/// as a generator that gives no biomes.
pub(crate) fn biomes(ticket: u64, bytes: &[u8]) -> Answer<Vec<u32>> {
    let result = match decode_biomes_answer(bytes) {
        Some(answer) => answer.map_err(Error::from),
        None => Err(Error::new("the answer of the generator is not valid")),
    };
    Answer::new(ticket, result)
}

#[cfg(orewyn_worlds)]
mod calls {
    use orewyn_shared::world::codec::encode_block_positions;

    use crate::BlockPos;
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::blocks::read;

    impl Ctx {
        /// Asks for the biomes that the world's generator puts at `positions`, also where
        /// nothing was ever generated. No chunk is read, loaded or saved. So the answer does
        /// not show biomes that were changed in a chunk. [`Ctx::biomes`] reads those.
        ///
        /// The generator answers beside the tick. The answer arrives in a later tick at
        /// `#[orewyn::fetched_biomes]`, one ID in the biome registry for each position. A
        /// call names at most 16384 positions, one for each pixel of a map. It counts
        /// towards the 4 searches that a plugin can have open ([`Ctx::locate_biome`]).
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn ask(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
        ///     ctx.fetch_biomes(world, &[[1000, 64, 1000].into()])?;
        ///     Ok(())
        /// }
        ///
        /// fn sampled(ctx: &mut Ctx, reply: &Answer<Vec<u32>>) {
        ///     if let Ok(biomes) = &reply.result {
        ///         ctx.info(format!("{biomes:?}"));
        ///     }
        /// }
        /// # let _ = (ask, sampled);
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale or the world has no generator. When the positions are
        /// none, too many or out of range, 4 searches are open or the permission is missing.
        pub fn fetch_biomes(
            &mut self,
            world: WorldHandle,
            positions: &[BlockPos],
        ) -> Result<Ticket, Error> {
            let bytes = encode_block_positions(positions);
            let ticket = read::fetch_biomes(world.to_wit(), &bytes)?;
            Ok(Ticket(ticket))
        }
    }
}
