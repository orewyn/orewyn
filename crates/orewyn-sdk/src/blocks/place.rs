//! Placing vanilla structure files, read with [`structure_file`](crate::structure_file).

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::structure_file::Structure;

use super::{BlockEntity, BlockState};
use crate::BlockPos;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;

impl Ctx {
    /// Places a vanilla structure file, as a structure block saves it, with its block
    /// entities, over as many ticks as it takes. Its lowest corner lands at `at`. A position
    /// that the file leaves out keeps its block, and neighbours do not react, so the blocks
    /// stay as saved. The structure is not turned or mirrored, its entities are not spawned,
    /// and its data is not upgraded from an older version. Needs `host:blocks/read` too, for
    /// the states by name.
    ///
    /// # Errors
    ///
    /// When the structure names a block state that does not exist, and as [`Ctx::build`].
    pub fn place(
        &mut self,
        world: WorldHandle,
        structure: &Structure,
        at: impl Into<BlockPos>,
    ) -> Result<(), Error> {
        let at: BlockPos = at.into();
        let states = self.block_states(&structure.palette)?;
        let shift = |BlockPos { x, y, z }: BlockPos| {
            BlockPos::new(
                at.x.saturating_add(x),
                at.y.saturating_add(y),
                at.z.saturating_add(z),
            )
        };
        let blocks = structure
            .blocks
            .iter()
            .filter_map(|b| Some((shift(b.pos), *states.get(b.state)?)))
            .collect();
        let entities = structure
            .blocks
            .iter()
            .filter_map(|b| {
                Some(BlockEntity {
                    at: shift(b.pos),
                    nbt: b.entity.clone()?,
                })
            })
            .collect();
        self.build(world, blocks, entities, false)
    }

    /// The states of a palette of names.
    fn block_states(&mut self, palette: &[String]) -> Result<Vec<BlockState>, Error> {
        palette.iter().map(|name| self.block_state(name)).collect()
    }
}
