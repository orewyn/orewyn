//! The save button of a test instance block, as vanilla's `StructureBlockEntity`
//! saves the box of a structure.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::place::{OFFSET, around};
use super::run::translated;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MAX_STRUCTURE_SIDE, Structure, StructureBlock, TestDefinition, TestInstance};

impl State {
    /// Saves the structure of the test instance block at `pos`, under the structure of its
    /// test, or under the test's own ID where no pack has the test yet.
    pub(super) fn save_test(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        data: &TestInstance,
    ) {
        let test = self.test_definition(data.test.as_deref());
        let turn = test
            .as_ref()
            .map_or(data.rotation, |t| t.rotation.then(data.rotation));
        // The size on the screen, which may have grown past the structure that there is.
        let size = match &test {
            Some(TestDefinition {
                structure: Some(s), ..
            }) if data.size == [0; 3] => s.size,
            _ => data.size,
        };
        let id = test.map(|t| t.structure_id).or_else(|| data.test.clone());
        let fits = size.iter().all(|s| (1..=MAX_STRUCTURE_SIDE).contains(s));
        let saved = id.filter(|_| fits).is_some_and(|id| {
            // The box in the world is turned; the file is not. Vanilla saves the box as it
            // stands, which the next run would turn a second time.
            let boxed = turn.size(size);
            let structure = self.structure_at(world, pos, boxed);
            let store = self.player_settings.tests.as_ref();
            store.is_some_and(|t| t.save(&id, &t.turn(&structure, turn.inverse())))
        });
        if !saved {
            let [x, y, z] = pos.map(|v| v.to_string());
            let key = "test_instance_block.error.unable_to_save";
            self.send_command(player, translated(key, vec![x, y, z]));
        }
    }

    /// The blocks in the box of the test instance block at `pos`, without the air.
    fn structure_at(&self, world: &str, pos: Pos, size: [i32; 3]) -> Structure {
        let mut blocks = Vec::new();
        let chunks = self.chunks.get(world);
        for at in around(pos, size, false) {
            let Some((chunks, registry)) = chunks.and_then(|c| Some((c, c.registry()?))) else {
                break;
            };
            let Some(state) = chunks.state(at) else {
                continue;
            };
            let (Some(info), Some(name)) = (registry.state(state), registry.block_name(state))
            else {
                continue;
            };
            if registry.is_air(state) {
                continue;
            }
            let properties = info.pairs().map(|(k, v)| (k.to_owned(), v.to_owned()));
            let [x, y, z] = [0, 1, 2].map(|i| at[i] - pos[i] - OFFSET[i]);
            blocks.push(StructureBlock {
                pos: [x, y, z],
                name: name.to_owned(),
                properties: properties.collect(),
                nbt: chunks.block_entity(at).map(<[u8]>::to_vec),
            });
        }
        Structure { size, blocks }
    }
}
