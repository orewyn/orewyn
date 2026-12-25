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
        let saved = self
            .saved_box(world, pos, settings)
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

    /// What a save of the block at `pos` takes: the blocks of its box and, unless it
    /// ignores them, the entities. `None` for a block that does not save.
    pub(super) fn saved_box(
        &self,
        world: &str,
        pos: Pos,
        settings: &StructureSettings,
    ) -> Option<Structure> {
        if settings.mode != StructureMode::Save || settings.size.iter().any(|s| *s <= 0) {
            return None;
        }
        let origin = [0, 1, 2].map(|i| pos[i] + settings.offset[i]);
        let mut structure = self.structure_at(world, origin, settings.size, true)?;
        if !settings.ignore_entities {
            structure.entities = self.entities_of(world, origin, settings.size);
        }
        Some(structure)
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
                    let Some(state) = chunks.state(at) else {
                        // Outside the build height there is nothing; a height of 0 is in
                        // every dimension, so no block there means no chunk.
                        chunks.state([at[0], 0, at[2]])?;
                        continue;
                    };
                    let (info, name) = (registry.state(state)?, registry.block_name(state)?);
                    if name == VOID || (!air && registry.is_air(state)) {
                        continue;
                    }
                    let properties = info.pairs().map(|(k, v)| (k.to_owned(), v.to_owned()));
                    let nbt = chunks.block_entity(at).map(<[u8]>::to_vec);
                    let group = (nbt.is_some(), !chunks.conducts(state), [y, x, z]);
                    let block = StructureBlock {
                        pos: [x, y, z],
                        name: name.to_owned(),
                        properties: properties.collect(),
                        nbt,
                    };
                    blocks.push((group, block));
                }
            }
        }
        // Vanilla's order, which the seed of a lower integrity draws along: whole blocks,
        // the others, then those with a block entity, each by y, x and z.
        blocks.sort_by_key(|b| b.0);
        let blocks = blocks.into_iter().map(|b| b.1).collect();
        Some(Structure {
            size,
            blocks,
            entities: Vec::new(),
        })
    }
}
