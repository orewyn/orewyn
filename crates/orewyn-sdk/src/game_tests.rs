//! Running the game tests of data packs (`host:tests/run`), as `/test` does. It needs the
//! permission `host:tests/run` and a world-aware plugin world.
//!
//! A test runs at a test instance block. One test runs at a time, so a run stops the one
//! before it. The result arrives in a later tick at `#[orewyn::test_ended]`. The changes are
//! made at the end of the tick, and a plugin makes at most 64 in one tick.
//!
//! ```
//! use orewyn::game_tests::{Ended, Outcome};
//! use orewyn::prelude::*;
//!
//! fn run(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     ctx.run_test(world, [0, 64, 0], "acme:doors", 1)
//! }
//!
//! fn ended(ctx: &mut Ctx, test: &Ended) {
//!     if let Outcome::Failed(why) = &test.outcome {
//!         ctx.info(format!("{}: {why}", test.test));
//!     }
//! }
//! # let _ = (run, ended);
//! ```

use alloc::string::{String, ToString};

/// The sender of the host's answer.
pub(crate) const SENDER: &str = "host:tests/run";

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It succeeded.
    Passed,
    /// It failed, with vanilla's words for why.
    Failed(String),
    /// Another run, a stop, a reset, or the end of its world stopped it.
    Stopped,
    /// It did not start, with why, such as a test that no data pack has.
    NotRun(String),
}

/// The result of a run, for `#[orewyn::test_ended]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// The number that the plugin gave the run.
    pub tag: u32,
    /// The ID of the test. It is empty when the block had none and did not run.
    pub test: String,
    /// How it ended.
    pub outcome: Outcome,
    /// Whether the data pack says that the test must pass.
    pub required: bool,
    /// The tick of the test on which it ended.
    pub ticks: i32,
}

impl Ended {
    /// Reads the bytes of the host's message.
    pub(crate) fn read(tag: u64, payload: &[u8]) -> Option<Self> {
        let (&[outcome, required], rest) = payload.split_first_chunk::<2>()?;
        let (ticks, words) = rest.split_first_chunk::<4>()?;
        let (test, why) = core::str::from_utf8(words).ok()?.split_once('\n')?;
        let outcome = match outcome {
            0 => Outcome::Passed,
            1 => Outcome::Failed(why.to_string()),
            2 => Outcome::Stopped,
            3 => Outcome::NotRun(why.to_string()),
            _ => return None,
        };
        Some(Self {
            tag: u32::try_from(tag).ok()?,
            test: test.to_string(),
            outcome,
            required: required != 0,
            ticks: i32::from_le_bytes(*ticks),
        })
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use crate::BlockPos;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::tests::run;

    fn bytes(at: impl Into<BlockPos>) -> Vec<u8> {
        let at: BlockPos = at.into();
        <[i32; 3]>::from(at)
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    impl Ctx {
        /// Places a test instance block for `test`, such as `acme:doors`, at `at` and runs
        /// it. With a `tag` other than 0, `#[orewyn::test_ended]` gets the result.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the plugin changed tests 64 times in this tick or the
        /// permission is missing. A test that cannot run ends as
        /// [`Outcome::NotRun`](crate::game_tests::Outcome).
        pub fn run_test(
            &mut self,
            world: WorldHandle,
            at: impl Into<BlockPos>,
            test: &str,
            tag: u32,
        ) -> Result<(), Error> {
            Ok(run::run(world.to_wit(), &bytes(at), test, tag)?)
        }

        /// Runs the test instance block at `at` with its settings, as `/test runclosest`
        /// does with the block that is closest.
        ///
        /// # Errors
        ///
        /// As [`Ctx::run_test`].
        pub fn rerun_test(
            &mut self,
            world: WorldHandle,
            at: impl Into<BlockPos>,
            tag: u32,
        ) -> Result<(), Error> {
            self.run_test(world, at, "", tag)
        }

        /// Places the structure of the test instance block at `at` anew and stops its run.
        /// Where no test instance block is, nothing happens.
        ///
        /// # Errors
        ///
        /// As [`Ctx::run_test`].
        pub fn reset_test(
            &mut self,
            world: WorldHandle,
            at: impl Into<BlockPos>,
        ) -> Result<(), Error> {
            Ok(run::reset(world.to_wit(), &bytes(at))?)
        }

        /// Takes away the test instance block at `at`, its barriers and what stands in the
        /// box of its structure. Where no test instance block is, nothing happens.
        ///
        /// # Errors
        ///
        /// As [`Ctx::run_test`].
        pub fn clear_test(
            &mut self,
            world: WorldHandle,
            at: impl Into<BlockPos>,
        ) -> Result<(), Error> {
            Ok(run::clear(world.to_wit(), &bytes(at))?)
        }

        /// Says why [`Ctx::run_test`] with this `test` would not start now, so that a
        /// command answers at once, as `/test` does. `test` is an ID. For a block that is
        /// there, read the ID from its block entity.
        ///
        /// # Errors
        ///
        /// The reason in vanilla's words, a stale handle or a missing permission.
        #[allow(
            clippy::unused_self,
            reason = "a call to the host goes through the context"
        )]
        pub fn check_test(
            &self,
            world: WorldHandle,
            at: impl Into<BlockPos>,
            test: &str,
        ) -> Result<(), Error> {
            Ok(run::check(world.to_wit(), &bytes(at), test)?)
        }

        /// Whether the function of a test environment runs the command that asks. Such a
        /// command cannot run, reset, clear or stop tests.
        ///
        /// # Errors
        ///
        /// When the permission is missing.
        #[allow(
            clippy::unused_self,
            reason = "a call to the host goes through the context"
        )]
        pub fn in_test_environment(&self) -> Result<bool, Error> {
            Ok(run::in_environment()?)
        }

        /// Stops the tests of every world.
        ///
        /// # Errors
        ///
        /// When the plugin changed tests 64 times in this tick or the permission is missing.
        #[allow(
            clippy::unused_self,
            reason = "a call to the host goes through the context"
        )]
        pub fn stop_tests(&mut self) -> Result<(), Error> {
            Ok(run::stop()?)
        }
    }
}
