//! The save button of a test instance block, as vanilla's `StructureBlockEntity`
//! saves the box of a structure.

use orewyn_shared::world::behaviour::Pos;

use super::place::OFFSET;
use super::run::translated;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MAX_STRUCTURE_SIDE, TestDefinition, TestInstance};

impl State {
    /// Saves the structure of the test instance block at `pos`, under the structure of its
    /// test, or under the test's own ID where no pack has the test yet.
    pub(super) fn save_test(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        data: &TestInstance,
    ) -> bool {
        let test = self.test_definition(data.test.as_deref());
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
            let origin = [0, 1, 2].map(|i| pos[i] + OFFSET[i]);
            self.structure_at(world, origin, size, false)
                .is_some_and(|mut structure| {
                    if !data.ignore_entities {
                        structure.entities = self.entities_of(world, origin, size);
                    }
                    let store = self.player_settings.tests.as_ref();
                    store.is_some_and(|t| t.save(&id, &structure))
                })
        });
        if !saved {
            let [x, y, z] = pos.map(|v| v.to_string());
            let key = "test_instance_block.error.unable_to_save";
            self.send_command(player, translated(key, vec![x, y, z]));
        }
        saved
    }
}
