//! The calls of `host:blocks` that read and set single positions.

use alloc::string::String;
use alloc::vec::Vec;

use super::{BiomeId, BlockState, BoxMove, HeightKind};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::blocks::{read, write};
use crate::{BlockPos, Vec3};

/// The answer of the host for a position that has none.
const NONE: u32 = u32::MAX;

pub(crate) fn pack(at: &[impl Into<BlockPos> + Copy]) -> Vec<u8> {
    at.iter()
        .flat_map(|&p| <[i32; 3]>::from(p.into()).map(i32::to_le_bytes))
        .flatten()
        .collect()
}

fn words(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Blocks as the host contracts take them: 16 bytes each.
pub(crate) fn block_bytes(blocks: &[(impl Into<BlockPos> + Copy, BlockState)]) -> Vec<u8> {
    blocks
        .iter()
        .flat_map(|&(at, s)| {
            let BlockPos { x, y, z } = at.into();
            [x, y, z, s.0.cast_signed()].map(i32::to_le_bytes)
        })
        .flatten()
        .collect()
}

impl Ctx {
    /// The block state with this name, such as `minecraft:oak_log[axis=y]`. Without
    /// properties it is the default state of the block. With properties, give all of them.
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

    /// The block entity type of the block of a state, such as `minecraft:sign` for an oak
    /// sign, or `None` for a block without one. A block that was never written has a type
    /// but nothing in [`Ctx::block_entities`].
    ///
    /// # Errors
    ///
    /// When no such state exists.
    pub fn block_entity_type(&self, state: BlockState) -> Result<Option<String>, Error> {
        let kind = read::block_entity_type(state.0)?;
        Ok((!kind.is_empty()).then_some(kind))
    }

    /// The block at a position, or `None` if its chunk is neither loaded
    /// nor fetched.
    ///
    /// The first read in a section of 16 by 16 by 16 blocks copies the section. Then the next
    /// reads there cost no host call. The copies last for this call of the plugin. As with every
    /// read, a block that this call sets is not seen yet.
    ///
    /// # Errors
    ///
    /// When the world handle is stale or the permission is missing.
    pub fn block(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
    ) -> Result<Option<BlockState>, Error> {
        let at: BlockPos = at.into();
        self.sections.block(world, at.into())
    }

    /// The blocks at positions, in order. A position is `None` where the chunk is neither
    /// loaded nor fetched.
    ///
    /// # Errors
    ///
    /// When the world handle is stale or the permission is missing.
    pub fn blocks(
        &mut self,
        world: WorldHandle,
        at: &[impl Into<BlockPos> + Copy],
    ) -> Result<Vec<Option<BlockState>>, Error> {
        let bytes = read::blocks(world.to_wit(), &pack(at))?;
        Ok(words(&bytes)
            .map(|v| (v != NONE).then_some(BlockState(v)))
            .collect())
    }

    /// How far boxes get before the blocks stop them, one motion for each move, in order. It is
    /// the physics that the instance checks players with: y first, then the shorter horizontal
    /// axis, with a step up. A chunk that is not loaded stops nothing. You can call it in decide.
    ///
    /// # Errors
    ///
    /// When the world has no `physics`, a number is not finite or the world handle is stale.
    /// Also when the boxes of the call sweep more than 65536 blocks together or the permission is
    /// missing.
    pub fn collide(&mut self, world: WorldHandle, moves: &[BoxMove]) -> Result<Vec<Vec3>, Error> {
        let mut packed = Vec::with_capacity(moves.len() * 64);
        for m in moves {
            for v in [m.feet, m.motion].into_iter().flat_map(<[f64; 3]>::from) {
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
        Ok(left
            .iter()
            .map(|m| m.map(f64::from_le_bytes).into())
            .collect())
    }

    /// Whether a block state has a collision box, as the physics of the world has it.
    ///
    /// # Errors
    ///
    /// When the world has no `physics`, the world handle is stale or the permission is
    /// missing.
    pub fn has_collision(&mut self, world: WorldHandle, state: BlockState) -> Result<bool, Error> {
        Ok(read::has_collision(world.to_wit(), state.0)?)
    }

    /// Whether rain falls on the block at each position, in order. Rain falls when it rains in
    /// the world, the block sees the sky and the biome there gets rain, not snow.
    ///
    /// # Errors
    ///
    /// When the world handle is stale or the permission is missing.
    pub fn rains_at(
        &mut self,
        world: WorldHandle,
        at: &[impl Into<BlockPos> + Copy],
    ) -> Result<Vec<bool>, Error> {
        let bytes = read::rain(world.to_wit(), &pack(at))?;
        Ok(bytes.iter().map(|&b| b != 0).collect())
    }

    /// Sets blocks at the end of the tick (`host:blocks/write`). With `updates` the neighbours
    /// react. A plugin writes at most 32768 blocks in one tick.
    ///
    /// A temporary world loads the chunks that are written, also far from every player. Where
    /// its generator has still to finish a chunk, the write waits for it. In a world with
    /// storage, a block in a chunk that is not loaded is left out.
    ///
    /// # Errors
    ///
    /// When the world handle is stale, a state does not exist, the limit is passed or the
    /// permission is missing.
    pub fn set_blocks(
        &mut self,
        world: WorldHandle,
        blocks: &[(impl Into<BlockPos> + Copy, BlockState)],
        updates: bool,
    ) -> Result<(), Error> {
        Ok(write::set(world.to_wit(), &block_bytes(blocks), updates)?)
    }

    /// The biomes at positions, in order. A position is `None` where the chunk is neither
    /// loaded nor fetched.
    ///
    /// # Errors
    ///
    /// When the world handle is stale or the permission is missing.
    pub fn biomes(
        &mut self,
        world: WorldHandle,
        at: &[impl Into<BlockPos> + Copy],
    ) -> Result<Vec<Option<BiomeId>>, Error> {
        let bytes = read::biomes(world.to_wit(), &pack(at))?;
        Ok(words(&bytes)
            .map(|v| (v != NONE).then_some(BiomeId(v)))
            .collect())
    }

    /// Sets the biome of blocks at the end of the tick (`host:blocks/write`). Clients see it
    /// and the chunk is saved. To set the biome of a box, name each of its blocks. The biomes
    /// count towards the 32768 blocks that a plugin writes in one tick.
    ///
    /// Chunks that are not loaded are treated as [`Self::set_blocks`] treats them.
    ///
    /// # Errors
    ///
    /// When the world handle is stale, a biome does not exist, the limit is passed or the
    /// permission is missing.
    pub fn set_biomes(
        &mut self,
        world: WorldHandle,
        biomes: &[(impl Into<BlockPos> + Copy, BiomeId)],
    ) -> Result<(), Error> {
        let bytes: Vec<u8> = biomes
            .iter()
            .flat_map(|&(at, b)| {
                let BlockPos { x, y, z } = at.into();
                [x, y, z, b.0.cast_signed()].map(i32::to_le_bytes)
            })
            .flatten()
            .collect();
        Ok(write::set_biomes(world.to_wit(), &bytes)?)
    }

    /// The y of the first free block above the top block of the column of `at`, whose `y`
    /// does not count. It is `None` if the chunk is not loaded.
    ///
    /// # Errors
    ///
    /// When the world handle is stale or the permission is missing.
    pub fn height(
        &mut self,
        world: WorldHandle,
        kind: HeightKind,
        at: impl Into<BlockPos>,
    ) -> Result<Option<i32>, Error> {
        let BlockPos { x, z, .. } = at.into();
        let column: Vec<u8> = [x, z].iter().flat_map(|v| v.to_le_bytes()).collect();
        let bytes = read::height(world.to_wit(), kind as u8, &column)?;
        Ok(words(&bytes)
            .next()
            .map(u32::cast_signed)
            .filter(|v| *v != i32::MIN))
    }
}
