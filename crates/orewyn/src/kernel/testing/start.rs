//! Placing, starting and stopping a test.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;

use super::run::TestRun;
use crate::kernel::tick::State;
use crate::model::{TestDefinition, TestInstance, TestProgress};

impl State {
    /// Stops the tests of every world, as vanilla clears its ticker.
    pub(crate) fn stop_tests(&mut self) {
        self.chunks
            .values_mut()
            .for_each(|c| c.live.test_run = None);
    }

    /// Places the structure of `test` anew at the block at `pos`, not running.
    pub(crate) fn reload_test(
        &mut self,
        world: &str,
        pos: Pos,
        data: &TestInstance,
        test: &TestDefinition,
    ) {
        // A run of another block goes on, as in vanilla.
        self.stop_test(world, Some(pos));
        if let Some(structure) = &test.structure {
            self.place_test(world, pos, structure);
        }
        let status = TestProgress::Cleared;
        let data = TestInstance {
            status,
            ..data.clone()
        };
        self.write_test_instance(world, pos, &data);
    }

    /// Places the structure of `test` at the block at `pos` and runs it, in place of
    /// every other run.
    pub(crate) fn start_run(
        &mut self,
        world: &str,
        pos: Pos,
        data: &TestInstance,
        test: TestDefinition,
    ) {
        let Some(structure) = &test.structure else {
            return;
        };
        self.stop_tests();
        self.place_test(world, pos, structure);
        if !test.sky_access {
            self.encase_test(world, pos, structure.size);
        }
        let status = TestProgress::Running;
        let data = TestInstance {
            status,
            ..data.clone()
        };
        self.write_test_instance(world, pos, &data);
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.live.test_run = Some(TestRun {
                at: pos,
                tick: -test.setup_ticks.saturating_add(1),
                test: Arc::new(test),
            });
        }
    }

    /// Stops the test of the world, or only the one of the block at `of`.
    pub(super) fn stop_test(&mut self, world: &str, of: Option<Pos>) {
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks
                .live
                .test_run
                .take_if(|run| of.is_none_or(|at| run.at == at));
        }
    }
}
