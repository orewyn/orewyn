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
    }
}
