//! Placing builds saved as files: the schematics and vanilla structures of
//! [`satchel`](crate::satchel).

use alloc::string::String;
use alloc::vec::Vec;

use satchel::schematic::Schematic;
use satchel::structure::Structure;

use super::{BlockEntity, BlockState};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;

/// The NBT of a schematic's block entity with its type as `id`, which `host:blocks` names it
/// by. `data` is network NBT: the compound tag, its entries and the end tag.
fn with_id(id: &str, data: &[u8]) -> Vec<u8> {
    let Some((tag @ 10, entries)) = data.split_first() else {
        return data.to_vec();
    };
    let mut out = Vec::with_capacity(data.len() + id.len() + 7);
    out.extend([*tag, 8, 0, 2, b'i', b'd']);
    out.extend(u16::try_from(id.len()).unwrap_or(0).to_be_bytes());
    out.extend(id.as_bytes());
    out.extend(entries);
    out
}

impl Ctx {
    /// Places a schematic, air included, with its block entities, over as many ticks as it
    /// takes. Its lowest corner lands at `at` plus its offset. Neighbours do not react, so the
    /// blocks stay as saved. Needs `host:blocks/read` too, for the states by name.
    ///
    /// # Errors
    ///
    /// When the schematic names a block state that does not exist, and as [`Ctx::build`].
    pub fn paste(
        &mut self,
        world: WorldHandle,
        schematic: &Schematic,
        [x, y, z]: [i32; 3],
    ) -> Result<(), Error> {
        let states = self.block_states(&schematic.palette)?;
        let [ox, oy, oz] = schematic.offset;
        let low = [x + ox, y + oy, z + oz];
        let shift = |p: [i32; 3]| [0, 1, 2].map(|i| low[i].saturating_add(p[i]));
        let blocks = schematic
            .blocks()
            .zip(&schematic.indices)
            .filter_map(|((p, _), i)| {
                let state = states.get(usize::try_from(*i).ok()?)?;
                Some((shift([p.x, p.y, p.z]), *state))
            })
            .collect();
        let entities = schematic
            .block_entities
            .iter()
            .map(|e| BlockEntity {
                at: shift(e.pos),
                nbt: with_id(&e.id, &e.data),
            })
            .collect();
        self.build(world, blocks, entities, false)
    }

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
        at: [i32; 3],
    ) -> Result<(), Error> {
        let states = self.block_states(&structure.palette)?;
        let shift = |p: [i32; 3]| [0, 1, 2].map(|i| at[i].saturating_add(p[i]));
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
