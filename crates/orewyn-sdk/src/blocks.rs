//! Reading blocks, biomes and heights of loaded chunks (`host:blocks/read`), and setting
//! blocks (`host:blocks/write`).
//!
//! A read never loads a chunk: a position in a chunk that is not loaded gives `None`. States are
//! typed by name, such as `"minecraft:stone"` or `"minecraft:oak_log[axis=y]"`.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn is_stone(ctx: &mut Ctx, world: WorldHandle) -> Result<bool, Error> {
//!     let stone = ctx.block_state("minecraft:stone")?;
//!     Ok(ctx.block(world, [0, 60, 0])? == Some(stone))
//! }
//! # let _ = is_stone;
//! ```

/// A block state: the ID of the vanilla block report, which the Java client also uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockState(pub u32);

/// A biome: the ID in the biome registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BiomeId(pub u32);

/// Which heightmap to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightKind {
    /// The highest block that is not air.
    WorldSurface = 1,
    /// The highest block that blocks movement, under water.
    OceanFloor = 3,
    /// The highest block that blocks motion or holds a fluid.
    MotionBlocking = 4,
    /// Like `MotionBlocking`, without leaves.
    MotionBlockingNoLeaves = 5,
}

/// A box that tries to move, for [`Ctx::collide`](crate::Ctx::collide). [`BoxMove::player`] is a
/// standing player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxMove {
    /// Where its feet are.
    pub feet: [f64; 3],
    /// How far it wants to go.
    pub motion: [f64; 3],
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
    /// The highest step it climbs.
    pub step: f32,
    /// Whether it stands on the ground: only then it steps up without falling.
    pub on_ground: bool,
}

impl BoxMove {
    /// The move of a standing player.
    #[must_use]
    pub const fn player(feet: [f64; 3], motion: [f64; 3], on_ground: bool) -> Self {
        Self {
            feet,
            motion,
            width: 0.6,
            height: 1.8,
            step: 0.6,
            on_ground,
        }
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::{BiomeId, BlockState, BoxMove, HeightKind};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::blocks::{read, write};

    /// The answer of the host for a position that has none.
    const NONE: u32 = u32::MAX;

    fn pack(at: &[[i32; 3]]) -> Vec<u8> {
        at.iter()
            .flat_map(|p| p.iter().flat_map(|v| v.to_le_bytes()))
            .collect()
    }

    fn words(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    impl Ctx {
        /// The block state with this name, such as `minecraft:oak_log[axis=y]`. Without
        /// properties it is the default state of the block; with properties, give all of them.
        ///
        /// # Errors
        ///
        /// When no such state exists.
        pub fn block_state(&mut self, name: &str) -> Result<BlockState, Error> {
            Ok(BlockState(read::state_id(name)?))
        }

        /// The name of a block state.
        ///
        /// # Errors
        ///
        /// When no such state exists.
        pub fn block_state_name(&mut self, state: BlockState) -> Result<String, Error> {
            Ok(read::state_name(state.0)?)
        }

        /// The block at a position, or `None` if its chunk is not loaded.
        ///
        /// # Errors
        ///
        /// When the world handle is stale or the permission is missing.
        pub fn block(
            &mut self,
            world: WorldHandle,
            at: [i32; 3],
        ) -> Result<Option<BlockState>, Error> {
            Ok(self.blocks(world, &[at])?.pop().flatten())
        }

        /// The blocks at positions, in order; `None` where the chunk is not loaded.
        ///
        /// # Errors
        ///
        /// When the world handle is stale or the permission is missing.
        pub fn blocks(
            &mut self,
            world: WorldHandle,
            at: &[[i32; 3]],
        ) -> Result<Vec<Option<BlockState>>, Error> {
            let bytes = read::blocks(world.to_wit(), &pack(at))?;
            Ok(words(&bytes)
                .map(|v| (v != NONE).then_some(BlockState(v)))
                .collect())
        }

        /// How far boxes get before the blocks stop them, one motion for each move, in order. It is
        /// the physics that the instance checks players with: y first, then the shorter horizontal
        /// axis, with a step up. A chunk that is not loaded stops nothing. May run in decide.
        ///
        /// # Errors
        ///
        /// When the world has no `physics`, a number is not finite, the boxes of the call sweep
        /// more than 65536 blocks together, the world handle is stale or the permission is missing.
        pub fn collide(
            &mut self,
            world: WorldHandle,
            moves: &[BoxMove],
        ) -> Result<Vec<[f64; 3]>, Error> {
            let mut packed = Vec::with_capacity(moves.len() * 64);
            for m in moves {
                for v in m.feet.iter().chain(&m.motion) {
                    packed.extend_from_slice(&v.to_le_bytes());
                }
                for v in [m.width, m.height, m.step] {
                    packed.extend_from_slice(&v.to_le_bytes());
                }
                packed.extend_from_slice(&u32::from(m.on_ground).to_le_bytes());
            }
            let bytes = read::collide(world.to_wit(), &packed)?;
            let (axes, _) = bytes.as_chunks::<8>();
            let (left, _) = axes.as_chunks::<3>();
            Ok(left.iter().map(|m| m.map(f64::from_le_bytes)).collect())
        }

        /// Sets blocks of loaded chunks at the end of the tick (`host:blocks/write`). With
        /// `updates` the neighbours react. A plugin writes at most 32768 blocks in one tick.
        ///
        /// # Errors
        ///
        /// When the world handle is stale, a state does not exist, the limit is passed or the
        /// permission is missing.
        pub fn set_blocks(
            &mut self,
            world: WorldHandle,
            blocks: &[([i32; 3], BlockState)],
            updates: bool,
        ) -> Result<(), Error> {
            let bytes: Vec<u8> = blocks
                .iter()
                .flat_map(|([x, y, z], s)| [*x, *y, *z, s.0.cast_signed()].map(i32::to_le_bytes))
                .flatten()
                .collect();
            Ok(write::set(world.to_wit(), &bytes, updates)?)
        }

        /// The biomes at positions, in order; `None` where the chunk is not loaded.
        ///
        /// # Errors
        ///
        /// When the world handle is stale or the permission is missing.
        pub fn biomes(
            &mut self,
            world: WorldHandle,
            at: &[[i32; 3]],
        ) -> Result<Vec<Option<BiomeId>>, Error> {
            let bytes = read::biomes(world.to_wit(), &pack(at))?;
            Ok(words(&bytes)
                .map(|v| (v != NONE).then_some(BiomeId(v)))
                .collect())
        }

        /// The y of the first free block above the top block of a column, or `None` if its
        /// chunk is not loaded.
        ///
        /// # Errors
        ///
        /// When the world handle is stale or the permission is missing.
        pub fn height(
            &mut self,
            world: WorldHandle,
            kind: HeightKind,
            [x, z]: [i32; 2],
        ) -> Result<Option<i32>, Error> {
            let column: Vec<u8> = [x, z].iter().flat_map(|v| v.to_le_bytes()).collect();
            let bytes = read::height(world.to_wit(), kind as u8, &column)?;
            Ok(words(&bytes)
                .next()
                .map(u32::cast_signed)
                .filter(|v| *v != i32::MIN))
        }
    }
}
