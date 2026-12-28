//! The heights of columns (`host:blocks/read`).

use alloc::vec::Vec;

use super::HeightKind;
use super::calls::words;
use crate::BlockPos;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::blocks::read;

impl Ctx {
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
        let heights = self.heights(world, kind, &[at.into()])?;
        Ok(heights.into_iter().next().flatten())
    }

    /// [`Self::height`] for many columns in one call, in order.
    ///
    /// # Errors
    ///
    /// When the world handle is stale or the permission is missing.
    pub fn heights(
        &self,
        world: WorldHandle,
        kind: HeightKind,
        at: &[impl Into<BlockPos> + Copy],
    ) -> Result<Vec<Option<i32>>, Error> {
        let columns: Vec<u8> = at
            .iter()
            .flat_map(|&at| {
                let BlockPos { x, z, .. } = at.into();
                [x, z].map(i32::to_le_bytes)
            })
            .flatten()
            .collect();
        let bytes = read::height(world.to_wit(), kind as u8, &columns)?;
        Ok(words(&bytes)
            .map(u32::cast_signed)
            .map(|v| (v != i32::MIN).then_some(v))
            .collect())
    }
}
