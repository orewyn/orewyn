//! Facts about the instance that runs the plugin (`host:instance/read`, which
//! may run in decide). Needs the permission `host:instance/read` and a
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

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;
    use alloc::vec::Vec;
    use core::time::Duration;

    use crate::ctx::Ctx;
    use crate::world::host::instance::read;

    impl Ctx {
        /// Whether the instance accepts players without an account:
        /// `online-mode = false` and no proxy forwards players. `false` when the
        /// host refuses the call, so a feature for offline mode stays off.
        #[must_use]
        pub fn offline_mode(&self) -> bool {
            read::offline_mode().unwrap_or(false)
        }

        /// The version of orewyn; empty when the host refuses the call.
        #[must_use]
        pub fn orewyn_version(&self) -> String {
            read::orewyn_version().unwrap_or_default()
        }

        /// The release of the game, such as `26.4.1`; empty when the host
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

        /// The ticks a second that the instance keeps up: 20, or fewer when
        /// the average tick takes more than 50 milliseconds.
        #[must_use]
        pub fn tick_rate(&self) -> f64 {
            let micros = read::tick_time_micros().unwrap_or(0).max(50_000);
            1e6 / f64::from(u32::try_from(micros).unwrap_or(u32::MAX))
        }

        /// The most players at once; 0 when the host refuses the call.
        #[must_use]
        pub fn max_players(&self) -> u32 {
            read::max_players().unwrap_or(0)
        }

        /// The IDs of the plugins that run, sorted; empty when the host
        /// refuses the call.
        #[must_use]
        pub fn running_plugins(&self) -> Vec<String> {
            let ids = read::plugins().unwrap_or_default();
            ids.lines().map(String::from).collect()
        }

        /// The ID and version of each plugin that runs, sorted by ID; empty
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

        /// The name of the instance (`cluster.name`); empty when the config
        /// sets none and when the host refuses the call.
        #[must_use]
        pub fn instance_name(&self) -> String {
            read::instance_name().unwrap_or_default()
        }
    }
}
