//! What a plugin reads of chunks beyond blocks, biomes and heights: fetching the ones that
//! are not loaded, light and block entities.

use alloc::string::String;
use alloc::vec::Vec;

use crate::BlockPos;
pub use crate::db::Ticket;
use crate::error::Error;

pub(crate) const SENDER: &str = "host:blocks";
pub(crate) const POINTS: &str = "host:blocks/points";

/// The answer of a [`Ctx::find_points`](crate::Ctx) of this copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Points {
    /// The ticket that the call returned.
    pub ticket: Ticket,
    /// Where the points are, in no order that matters. An error says why the search failed.
    pub result: Result<Vec<BlockPos>, Error>,
}

pub(crate) fn points(ticket: u64, bytes: &[u8]) -> Points {
    let invalid = || Error::new("the answer of the search is not valid");
    let result = match bytes.split_first() {
        Some((0, at)) => match at.as_chunks::<12>() {
            (at, []) => Ok(at
                .iter()
                .map(|p| {
                    let (words, _) = p.as_chunks::<4>();
                    let word = |i: usize| words.get(i).copied().unwrap_or_default();
                    BlockPos::from([0, 1, 2].map(|i| i32::from_le_bytes(word(i))))
                })
                .collect()),
            _ => Err(invalid()),
        },
        Some((1, why)) => Err(Error::new(String::from_utf8_lossy(why))),
        _ => Err(invalid()),
    };
    Points {
        ticket: Ticket(ticket),
        result,
    }
}

/// The answer of a [`Ctx::fetch_chunks`](crate::Ctx) of this copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetched {
    /// The ticket that the call returned.
    pub ticket: Ticket,
    /// For each chunk, in the order asked, whether it can be read. It is `false` when the chunk is
    /// not stored. An error says why the fetch failed.
    pub result: Result<Vec<bool>, Error>,
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Fetched {
    let result = match bytes.split_first() {
        Some((0, found)) => Ok(found.iter().map(|f| *f == 1).collect()),
        Some((1, why)) => Err(Error::new(String::from_utf8_lossy(why))),
        _ => Err(Error::new("the answer of the fetch is not valid")),
    };
    Fetched {
        ticket: Ticket(ticket),
        result,
    }
}

/// The sky and block light of a position, each 0 to 15.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    /// Sky light, before the time of day darkens it.
    pub sky: u8,
    /// Light of blocks.
    pub block: u8,
}

/// A block entity, such as a chest or a sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEntity {
    /// Where it is.
    pub at: BlockPos,
    /// Its NBT compound, without the position keys.
    pub nbt: Vec<u8>,
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::{BlockEntity, Light, Ticket};
    use crate::blocks::calls::pack;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::blocks::read;
    use crate::{BlockPos, ChunkPos};

    fn columns(at: &[impl Into<ChunkPos> + Copy]) -> Vec<u8> {
        at.iter()
            .flat_map(|&p| <[i32; 2]>::from(p.into()).map(i32::to_le_bytes))
            .flatten()
            .collect()
    }

    fn entities(mut bytes: &[u8]) -> Vec<BlockEntity> {
        let mut out = Vec::new();
        while let Some((head, rest)) = bytes.split_first_chunk::<16>() {
            let (words, _) = head.as_chunks::<4>();
            let word = |i: usize| words.get(i).copied().unwrap_or_default();
            let len = u32::from_le_bytes(word(3)) as usize;
            let Some((nbt, rest)) = rest.split_at_checked(len) else {
                break;
            };
            out.push(BlockEntity {
                at: [0, 1, 2].map(|i| i32::from_le_bytes(word(i))).into(),
                nbt: nbt.to_vec(),
            });
            bytes = rest;
        }
        out
    }

    impl Ctx {
        /// Asks for chunks, by chunk position, whether they are loaded or not. The answer
        /// arrives in the next tick at `#[orewyn::fetched]`. The reads see the chunks during
        /// that tick only. A plugin fetches at most 64 chunks in one tick, so spread a large
        /// area over ticks. Nothing is generated, loaded into the world or saved.
        ///
        /// # Errors
        ///
        /// When the world handle is stale, the limit is passed or the permission is missing.
        pub fn fetch_chunks(
            &mut self,
            world: WorldHandle,
            at: &[impl Into<ChunkPos> + Copy],
        ) -> Result<Ticket, Error> {
            Ok(Ticket(read::fetch(world.to_wit(), &columns(at))?))
        }

        /// Asks for the points of interest of `kind`, such as `"minecraft:nether_portal"`. The
        /// search covers `radius` blocks around `center` on x and z, also in chunks that are not
        /// loaded. The answer arrives in the next tick at `#[orewyn::points_found]`. A radius is
        /// at most 128, and a plugin searches at most 4 times in one tick.
        ///
        /// # Errors
        ///
        /// When the world handle is stale, the kind is unknown, a limit is passed or the
        /// permission is missing.
        pub fn find_points(
            &mut self,
            world: WorldHandle,
            center: impl Into<BlockPos>,
            radius: u32,
            kind: &str,
        ) -> Result<Ticket, Error> {
            let center: BlockPos = center.into();
            let BlockPos { x, y, z } = center;
            let ticket = read::find_points(world.to_wit(), x, y, z, radius, kind)?;
            Ok(Ticket(ticket))
        }

        /// The light at positions, in order. A position is `None` where the chunk cannot be read or
        /// is not lit.
        ///
        /// # Errors
        ///
        /// When the world handle is stale or the permission is missing.
        pub fn light(
            &mut self,
            world: WorldHandle,
            at: &[impl Into<BlockPos> + Copy],
        ) -> Result<Vec<Option<Light>>, Error> {
            let bytes = read::light(world.to_wit(), &pack(at))?;
            Ok(bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[sky, block]| (sky <= 15 && block <= 15).then_some(Light { sky, block }))
                .collect())
        }

        /// The block entities of chunks, by chunk position. A chunk that is neither loaded
        /// nor fetched adds none.
        ///
        /// # Errors
        ///
        /// When there are over 4 MiB of them, the world handle is stale or the permission is
        /// missing.
        pub fn block_entities(
            &mut self,
            world: WorldHandle,
            chunks: &[impl Into<ChunkPos> + Copy],
        ) -> Result<Vec<BlockEntity>, Error> {
            let bytes = read::block_entities(world.to_wit(), &columns(chunks))?;
            Ok(entities(&bytes))
        }
    }
}
