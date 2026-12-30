//! Backups (`host:instance/backups`), pre-generation runs (`host:instance/pregeneration`)
//! and the profiler (`host:instance/profiler`). Each needs its permission and a
//! world-aware plugin world. What you read is as it stood when the tick began.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn nightly(ctx: &mut Ctx) -> Result<(), Error> {
//!     ctx.start_backup()
//! }
//! # let _ = nightly;
//! ```

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::instance::{backups, pregeneration, profiler};

    pub use backups::State as BackupStatus;
    pub use pregeneration::Run as PregenerationRun;
    pub use profiler::{Row as ProfileRow, Summary as ProfileReport};

    impl Ctx {
        /// Starts a backup at the end of the tick. [`Ctx::backups`] tells how it
        /// ended: wait until `ended` grows, then read `last`.
        ///
        /// # Errors
        ///
        /// The instance makes no backups, one runs already, or the host refuses
        /// the call.
        pub fn start_backup(&mut self) -> Result<(), Error> {
            Ok(backups::start()?)
        }

        /// The backups: whether one runs, how the last one ended and their names.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn backups(&self) -> Result<BackupStatus, Error> {
            Ok(backups::status()?)
        }

        /// Generates the square that reaches `radius` blocks from the spawn of
        /// `world`.
        ///
        /// # Errors
        ///
        /// The world is not saved or has a run, or the host refuses the call.
        pub fn start_pregeneration_around_spawn(
            &mut self,
            world: &str,
            radius: u32,
        ) -> Result<(), Error> {
            Ok(pregeneration::start_around_spawn(world, radius)?)
        }

        /// Generates the square that reaches `radius` blocks from the column
        /// `x`, `z`.
        ///
        /// # Errors
        ///
        /// As [`Ctx::start_pregeneration_around_spawn`], or the column is outside the
        /// world.
        pub fn start_pregeneration_around(
            &mut self,
            world: &str,
            x: f64,
            z: f64,
            radius: u32,
        ) -> Result<(), Error> {
            Ok(pregeneration::start_around(world, x, z, radius)?)
        }

        /// Generates what the border of `world` holds.
        ///
        /// # Errors
        ///
        /// As [`Ctx::start_pregeneration_around_spawn`].
        pub fn start_pregeneration_border(&mut self, world: &str) -> Result<(), Error> {
            Ok(pregeneration::start_border(world)?)
        }

        /// Pauses the run of `world`.
        ///
        /// # Errors
        ///
        /// No run, a paused one, or the host refuses the call.
        pub fn pause_pregeneration(&mut self, world: &str) -> Result<(), Error> {
            Ok(pregeneration::pause(world)?)
        }

        /// Resumes the paused run of `world`.
        ///
        /// # Errors
        ///
        /// No run, one that is not paused, or the host refuses the call.
        pub fn resume_pregeneration(&mut self, world: &str) -> Result<(), Error> {
            Ok(pregeneration::resume(world)?)
        }

        /// Cancels the run of `world`.
        ///
        /// # Errors
        ///
        /// No run, or the host refuses the call.
        pub fn cancel_pregeneration(&mut self, world: &str) -> Result<(), Error> {
            Ok(pregeneration::cancel(world)?)
        }

        /// The runs, sorted by world.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn pregeneration_runs(&self) -> Result<Vec<PregenerationRun>, Error> {
            Ok(pregeneration::runs()?)
        }

        /// Starts the profiler at the end of the phase of the tick.
        ///
        /// # Errors
        ///
        /// It runs already, or the host refuses the call.
        pub fn start_profiler(&mut self) -> Result<(), Error> {
            Ok(profiler::start()?)
        }

        /// Stops the profiler. [`Ctx::profiler_report`] has the result from the
        /// next tick.
        ///
        /// # Errors
        ///
        /// It does not run, or the host refuses the call.
        pub fn stop_profiler(&mut self) -> Result<(), Error> {
            Ok(profiler::stop()?)
        }

        /// Whether the profiler runs.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn profiler_running(&self) -> Result<bool, Error> {
            Ok(profiler::running()?)
        }

        /// The report of the last profiler run that ended.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn profiler_report(&self) -> Result<Option<ProfileReport>, Error> {
            Ok(profiler::report()?)
        }
    }
}

#[cfg(orewyn_worlds)]
pub use calls::{BackupStatus, PregenerationRun, ProfileReport, ProfileRow};
