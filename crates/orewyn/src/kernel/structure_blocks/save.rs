//! Reading a box of the world as a structure, and the save button.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::tick::State;
use crate::model::{Structure, StructureBlock, StructureMode, StructureSettings};

/// The block that a save leaves out, so that a load keeps what is there.
const VOID: &str = "minecraft:structure_void";

impl State {
    /// Saves the box of the block at `pos`; the message key of how it went.
    pub(super) fn save_structure(
        &mut self,
        world: &str,
        pos: Pos,
        settings: &StructureSettings,
    ) -> &'static str {
        let fits = settings.mode == StructureMode::Save && settings.size.iter().all(|s| *s > 0);
        let origin = [0, 1, 2].map(|i| pos[i] + settings.offset[i]);
        let saved = fits
            && self
                .structure_at(world, origin, settings.size, true)
                .is_some_and(|structure| {
                    let store = self.player_settings.tests.as_ref();
                    store.is_some_and(|t| t.save(&settings.name, &structure))
                });
        if saved {
            "structure_block.save_success"
        } else {
            "structure_block.save_failure"
        }
    }

    /// The blocks in the box of `size` at `origin`, without structure voids and, unless
    /// `air`, without air. `None` where a chunk is not loaded.
    pub(crate) fn structure_at(
        &self,
        world: &str,
        origin: Pos,
        size: [i32; 3],
        air: bool,
    ) -> Option<Structure> {
        let chunks = self.chunks.get(world)?;
        let registry = chunks.registry()?;
        let mut blocks = Vec::new();
        for x in 0..size[0] {
            for y in 0..size[1] {
                for z in 0..size[2] {
                    let at = [origin[0] + x, origin[1] + y, origin[2] + z];
                    let state = chunks.state(at)?;
                    let (info, name) = (registry.state(state)?, registry.block_name(state)?);
                    if name == VOID || (!air && registry.is_air(state)) {
                        continue;
                    }
                    let properties = info.pairs().map(|(k, v)| (k.to_owned(), v.to_owned()));
                    blocks.push(StructureBlock {
                        pos: [x, y, z],
                        name: name.to_owned(),
                        properties: properties.collect(),
                        nbt: chunks.block_entity(at).map(<[u8]>::to_vec),
                    });
                }
            }
        }
        Some(Structure { size, blocks })
    }
}
