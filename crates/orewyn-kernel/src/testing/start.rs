//! Placing, starting and stopping a test.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;

use super::plugins::{Asker, Outcome};
use super::run::TestRun;
use crate::kernel::tick::State;
use crate::model::{TestDefinition, TestInstance, TestProgress};

impl State {
    /// Stops the tests of every world, as vanilla clears its ticker.
    pub(crate) fn stop_tests(&mut self) {
        let runs: Vec<(String, TestRun)> = self
            .chunks
            .iter_mut()
            .filter_map(|(world, c)| Some((world.clone(), c.live.test_run.take()?)))
            .collect();
        for (world, run) in runs {
            self.answer_ended(&run, Outcome::Stopped, "");
            self.restore_environment(&world, run.restore);
        }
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
            let entities = !data.ignore_entities;
            self.place_test(world, pos, structure, test.rotation, entities);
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
        asker: Option<Asker>,
    ) {
        let Some(structure) = &test.structure else {
            return;
        };
        self.stop_tests();
        let restore = self.apply_environment(world, &test.conditions);
        let entities = !data.ignore_entities;
        self.place_test(world, pos, structure, test.rotation, entities);
        if !test.sky_access {
            self.encase_test(world, pos, test.rotation.size(structure.size));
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
                restore,
                asker,
            });
        }
    }

    /// Takes the run of the world, or only the one of the block at `of`, and ends its
    /// environment. The caller answers who asked for it.
    pub(super) fn take_test(&mut self, world: &str, of: Option<Pos>) -> Option<TestRun> {
        let chunks = self.chunks.get_mut(world)?;
        let mut run = chunks
            .live
            .test_run
            .take_if(|run| of.is_none_or(|at| run.at == at))?;
        self.restore_environment(world, std::mem::take(&mut run.restore));
        Some(run)
    }

    /// Stops the test of the world, or only the one of the block at `of`.
    pub(crate) fn stop_test(&mut self, world: &str, of: Option<Pos>) {
        if let Some(run) = self.take_test(world, of) {
            self.answer_ended(&run, Outcome::Stopped, "");
        }
    }
}
