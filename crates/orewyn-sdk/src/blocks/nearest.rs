//! The nearest biome or point of interest (`host:blocks/read`), as `/locate biome` and
//! `/locate poi` find them, and the answer of `Ctx::find_structure`.

use alloc::string::String;

use orewyn_shared::world::codec::decode_nearest;

use crate::BlockPos;
use crate::answer::Answer;
use crate::error::Error;

pub(crate) const NEAREST: &str = "host:blocks/located";

/// What a search for the nearest biome, point of interest or structure found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nearest {
    /// The ID of the biome, the type of point or the structure, which a tag does not say.
    pub id: String,
    /// Where it is.
    pub at: BlockPos,
}

/// The result is `None` when there is none in reach. An error says why the search failed,
/// such as a biome that does not exist.
pub(crate) fn nearest(ticket: u64, bytes: &[u8]) -> Answer<Option<Nearest>> {
    let result = match decode_nearest(bytes) {
        Some(answer) => answer
            .map(|found| {
                found.map(|found| Nearest {
                    id: found.id,
                    at: found.at.into(),
                })
            })
            .map_err(Error::from),
        None => Err(Error::new("the answer of the search is not valid")),
    };
    Answer::new(ticket, result)
}

#[cfg(orewyn_worlds)]
mod calls {
    use crate::BlockPos;
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::blocks::read;

    impl Ctx {
        /// Asks for the biome nearest to `from`, as `/locate biome` does. `biome` is an ID
        /// such as `"minecraft:cherry_grove"`, or a tag of biomes such as
        /// `"#minecraft:is_forest"`. The world's generator answers, so ground that was never
        /// generated counts, and nothing is loaded.
        ///
        /// The search runs beside the tick. The answer arrives in a later tick at
        /// `#[orewyn::located_nearest]`. A plugin has at most 4 searches open, those of
        /// [`Ctx::locate_structure`] included.
        ///
        /// ```
        /// use orewyn::blocks::Nearest;
        /// use orewyn::prelude::*;
        ///
        /// fn search(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
        ///     ctx.locate_biome(world, "#minecraft:is_forest", [0, 64, 0])?;
        ///     ctx.locate_point(world, "minecraft:meeting", [0, 64, 0])?;
        ///     Ok(())
        /// }
        ///
        /// fn found(ctx: &mut Ctx, reply: &Answer<Option<Nearest>>) {
        ///     if let Ok(Some(nearest)) = &reply.result {
        ///         ctx.info(format!("{}: {}", nearest.id, nearest.at.x));
        ///     }
        /// }
        /// # let _ = (search, found);
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale or the world has no generator. When the name or position is
        /// out of range, 4 searches are open or the permission is missing.
        pub fn locate_biome(
            &mut self,
            world: WorldHandle,
            biome: &str,
            from: impl Into<BlockPos>,
        ) -> Result<Ticket, Error> {
            let BlockPos { x, y, z } = from.into();
            let ticket = read::locate_biome(world.to_wit(), x, y, z, biome)?;
            Ok(Ticket(ticket))
        }

        /// Asks for the point of interest of `kind` nearest to `from`, as `/locate poi` does.
        /// It looks 256 blocks away in a straight line, also in chunks that are not loaded.
        /// `kind` is a type such as `"minecraft:meeting"`, the point of a bell, or a tag of
        /// types with `#`. [`Ctx::find_points`] gives every point of a smaller area.
        ///
        /// The answer arrives in a later tick at `#[orewyn::located_nearest]`. A plugin has at
        /// most 4 searches open, those of [`Ctx::locate_structure`] included.
        ///
        /// # Errors
        ///
        /// When the world handle is stale, the kind is unknown, the position is out of range,
        /// 4 searches are open or the permission is missing.
        pub fn locate_point(
            &mut self,
            world: WorldHandle,
            kind: &str,
            from: impl Into<BlockPos>,
        ) -> Result<Ticket, Error> {
            let BlockPos { x, y, z } = from.into();
            let ticket = read::locate_point(world.to_wit(), x, y, z, kind)?;
            Ok(Ticket(ticket))
        }
    }
}
