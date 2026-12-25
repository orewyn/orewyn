//! The buttons of a test instance block, as vanilla's `TestInstanceBlockEntity`.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;

use super::run::{TestRun, translated};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{PlayerCommand, TestAction, TestDefinition, TestInstance, TestProgress};

impl State {
    pub(super) fn test_instance_action(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        action: TestAction,
        data: &TestInstance,
    ) {
        if matches!(action, TestAction::Init | TestAction::Query) {
            let test = self.test_definition(data.test.as_deref());
            let size = test.as_ref().and_then(|t| t.structure.as_ref());
            // Vanilla tells the size only of a test that is typed in.
            let size = size.map(|s| s.size);
            let status = PlayerCommand::TestStatus {
                test: test.as_ref().map(Self::describe_test),
                size: size.filter(|_| action == TestAction::Query),
            };
            self.send_command(player, status);
            return;
        }
        self.write_test_instance(world, pos, data);
        match action {
            TestAction::Reset => self.reset_test(player, world, pos, data),
            TestAction::Run => self.run_test(player, world, pos, data),
            TestAction::Save => self.save_test(player, world, pos, data),
            // `ponytail:` nothing is exported as SNBT. Upgrade path: with `/test export`.
            TestAction::Export => {
                let [x, y, z] = pos.map(|v| v.to_string());
                let key = "test_instance_block.error.unable_to_save";
                self.send_command(player, translated(key, vec![x, y, z]));
            }
            _ => {}
        }
    }

    /// The test of the block, if it has one with a structure; else the player hears why not.
    fn test_to_place(
        &mut self,
        player: EntityId,
        pos: Pos,
        data: &TestInstance,
    ) -> Option<TestDefinition> {
        let [x, y, z] = pos.map(|v| v.to_string());
        let error = match self.test_definition(data.test.as_deref()) {
            Some(test) if test.structure.is_some() => return Some(test),
            Some(_) => "test_instance_block.error.no_test_structure",
            None => "test_instance_block.error.no_test",
        };
        self.send_command(player, translated(error, vec![x, y, z]));
        None
    }

    fn reset_test(&mut self, player: EntityId, world: &str, pos: Pos, data: &TestInstance) {
        let Some(test) = self.test_to_place(player, pos, data) else {
            return;
        };
        // A run of another block goes on, as in vanilla.
        self.stop_test(world, Some(pos));
        if let Some(structure) = &test.structure {
            self.place_test(world, pos, structure);
        }
        // `ponytail:` not green, since a translated message carries no colour here.
        let key = "test_instance_block.reset_success";
        self.send_command(player, translated(key, vec![test.id]));
        let status = TestProgress::Cleared;
        self.write_test_instance(
            world,
            pos,
            &TestInstance {
                status,
                ..data.clone()
            },
        );
    }

    fn run_test(&mut self, player: EntityId, world: &str, pos: Pos, data: &TestInstance) {
        let Some(test) = self.test_to_place(player, pos, data) else {
            return;
        };
        let Some(structure) = &test.structure else {
            return;
        };
        // A new run stops every other one, as vanilla's ticker is cleared.
        self.chunks
            .values_mut()
            .for_each(|c| c.live.test_run = None);
        self.place_test(world, pos, structure);
        if !test.sky_access {
            self.encase_test(world, pos, structure.size);
        }
        let key = "test_instance_block.starting";
        self.send_command(player, translated(key, vec![test.id.clone()]));
        let status = TestProgress::Running;
        self.write_test_instance(
            world,
            pos,
            &TestInstance {
                status,
                ..data.clone()
            },
        );
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.live.test_run = Some(TestRun {
                at: pos,
                tick: -test.setup_ticks.saturating_add(1),
                test: Arc::new(test),
            });
        }
    }
}
