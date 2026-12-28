//! What plugins ask of the tests of data packs (`host:tests/run`).

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::behaviour::Pos;

use super::super::share::Limit;
use super::super::{Op, Sender, Worlds, lock_err};
use crate::kernel::testing::TestAsk;

/// The most changes of tests that one plugin asks for in one tick. A run places a structure.
const MAX_ASKS: usize = 64;

impl Worlds {
    /// Asks to run `test` at the block at `at`, or the test of the block there if `test` is
    /// empty, and for the result when `tag` is not 0.
    ///
    /// # Errors
    ///
    /// A stale world handle, or a plugin that changed tests [`MAX_ASKS`] times in this tick.
    pub fn run_test(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: Pos,
        test: String,
        tag: u32,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let ask = TestAsk::Run {
            world,
            at,
            test,
            tag,
        };
        self.push_test(by, ask)
    }

    /// Asks to place the structure of the test instance block at `at` anew, or with `clear`
    /// to take the block and its structure away.
    ///
    /// # Errors
    ///
    /// As [`Worlds::run_test`].
    pub fn change_test(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: Pos,
        clear: bool,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let ask = if clear {
            TestAsk::Clear { world, at }
        } else {
            TestAsk::Reset { world, at }
        };
        self.push_test(by, ask)
    }

    /// Asks to stop the tests of every world.
    ///
    /// # Errors
    ///
    /// A plugin that changed tests [`MAX_ASKS`] times in this tick.
    pub fn stop_all_tests(&self, by: &Sender<'_>) -> Result<(), String> {
        self.push_test(by, TestAsk::Stop)
    }

    fn push_test(&self, by: &Sender<'_>, ask: TestAsk) -> Result<(), String> {
        {
            let mut q = self.queue.lock().map_err(|_| lock_err())?;
            if q.share.used(by.plugin, Limit::Tests).0 >= MAX_ASKS {
                return Err(format!(
                    "a plugin changes tests at most {MAX_ASKS} times in one tick"
                ));
            }
            q.share.record(by.plugin, Limit::Tests, 1, 0);
        }
        self.push(by, Op::Test(ask))
    }
}
