//! Facts about the instance that runs the plugin (`host:instance/read`, which
//! you can call in decide) and its ticks (`host:instance/manage`). Stop, save and the
//! idle timeout need `host:instance/operate`. Each needs its permission and a
//! world-aware plugin world.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn motd(ctx: &Ctx) -> &'static str {
//!     if ctx.offline_mode() {
//!         "Development instance"
//!     } else {
//!         "Welcome"
//!     }
//! }
//! # let _ = motd;
//! ```

mod operate;

pub(crate) use operate::{SAVED_SENDER, saved};

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::time::Duration;

    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::instance::{manage, read};

    /// How the ticks of the instance are set, as `/tick` sets them.
    #[derive(Clone, Copy, Debug, PartialEq)]
    #[non_exhaustive]
    pub struct Ticking {
        /// The ticks a second that the instance aims for. It is 20 unless a plugin
        /// set another.
        pub rate: f32,
        /// Whether the game is frozen.
        pub frozen: bool,
        /// Ticks of a step that have not run.
        pub step_left: u32,
        /// Ticks of a sprint that have not run.
        pub sprint_left: u32,
    }

    impl Ticking {
        /// Whether entities and blocks stand still now: the game is frozen
        /// and no step or sprint runs.
        #[must_use]
        pub const fn stands(self) -> bool {
            self.frozen && self.step_left == 0 && self.sprint_left == 0
        }
    }

    impl Ctx {
        /// Whether the instance accepts players without an account:
        /// `online-mode = false` and no proxy forwards players. `false` when the
        /// host refuses the call, so a feature for offline mode stays off.
        #[must_use]
        pub fn offline_mode(&self) -> bool {
            read::offline_mode().unwrap_or(false)
        }

        /// The version of Orewyn. It is empty when the host refuses the call.
        #[must_use]
        pub fn orewyn_version(&self) -> String {
            read::orewyn_version().unwrap_or_default()
        }

        /// The release of the game, such as `26.4.1`. It is empty when the host
        /// refuses the call.
        #[must_use]
        pub fn minecraft_version(&self) -> String {
            read::minecraft_version().unwrap_or_default()
        }

        /// The average time of the last 100 ticks. Zero before the first tick
        /// ends and when the host refuses the call.
        #[must_use]
        pub fn tick_time(&self) -> Duration {
            Duration::from_micros(read::tick_time_micros().unwrap_or(0))
        }

        /// The ticks a second that the instance keeps up. It is the rate it aims
        /// for, 20 unless a plugin set another. It is lower when the average tick
        /// takes too long for that rate.
        #[must_use]
        pub fn tick_rate(&self) -> f64 {
            let aim = self.ticking().map_or(20.0, |t| f64::from(t.rate));
            let micros = read::tick_time_micros().unwrap_or(0).max(1);
            aim.min(1e6 / f64::from(u32::try_from(micros).unwrap_or(u32::MAX)))
        }

        /// How the ticks are set. Needs `host:instance/read`.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn ticking(&self) -> Result<Ticking, Error> {
            let (rate, frozen, step_left, sprint_left) = read::ticking()?;
            Ok(Ticking {
                rate,
                frozen,
                step_left,
                sprint_left,
            })
        }

        /// Sets the ticks a second, 1 to 10000, as `/tick rate`. Over 20 is as
        /// far as the machine keeps up. Needs `host:instance/manage`, as each
        /// function below does, and applies at the end of the phase of the
        /// tick that runs.
        ///
        /// # Errors
        ///
        /// The rate is out of range, or the host refuses the call.
        pub fn set_tick_rate(&mut self, rate: f32) -> Result<(), Error> {
            Ok(manage::set_tick_rate(rate)?)
        }

        /// Freezes or unfreezes the game, as `/tick freeze` and `unfreeze`:
        /// entities, blocks, time and weather stand still, while players and
        /// plugins act. Freezing ends a step and a sprint. Unfreezing leaves them
        /// running.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn set_frozen(&mut self, frozen: bool) -> Result<(), Error> {
            Ok(manage::set_frozen(frozen)?)
        }

        /// Runs `ticks` ticks of a frozen game, as `/tick step`. 0 ends a
        /// step. Does nothing when the game is not frozen.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn step_ticks(&mut self, ticks: u32) -> Result<(), Error> {
            Ok(manage::step(ticks)?)
        }

        /// Runs `ticks` ticks as fast as the machine can, as `/tick sprint`,
        /// also of a frozen game. 0 ends a sprint.
        ///
        /// # Errors
        ///
        /// The host refuses the call.
        pub fn sprint_ticks(&mut self, ticks: u32) -> Result<(), Error> {
            Ok(manage::sprint(ticks)?)
        }

        /// The most players at once. It is 0 when the host refuses the call.
        #[must_use]
        pub fn max_players(&self) -> u32 {
            read::max_players().unwrap_or(0)
        }

        /// The IDs of the plugins that run, sorted. The list is empty when the host
        /// refuses the call.
        #[must_use]
        pub fn running_plugins(&self) -> Vec<String> {
            let ids = read::plugins().unwrap_or_default();
            ids.lines().map(String::from).collect()
        }

        /// The ID and version of each plugin that runs, sorted by ID. The list is empty
        /// when the host refuses the call.
        #[must_use]
        pub fn running_plugin_versions(&self) -> Vec<(String, String)> {
            let lines = read::plugin_versions().unwrap_or_default();
            lines
                .lines()
                .filter_map(|l| l.split_once(' '))
                .map(|(id, version)| (id.into(), version.into()))
                .collect()
        }

        /// The name of the instance (`cluster.name`). It is empty when the config
        /// sets none and when the host refuses the call.
        #[must_use]
        pub fn instance_name(&self) -> String {
            read::instance_name().unwrap_or_default()
        }
    }
}

#[cfg(orewyn_worlds)]
pub use calls::Ticking;
