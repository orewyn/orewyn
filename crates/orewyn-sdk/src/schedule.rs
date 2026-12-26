//! Timers: run a handler later, once or on a repeat (`host:schedule/timers`).
//!
//! A timer has a name, which is also its data: `"respawn:7"`. When it is due, the
//! `#[orewyn::timer]` method of the copy that made it gets the name. A copy with nothing due
//! is not called, so a plugin needs no query and no count of ticks of its own.
//!
//! Scheduling a name again replaces that timer. A repeat of the same name and period keeps
//! its ticks, so `every` in `#[orewyn::start]` does not pile up or start over after a reload.
//! The host keeps the timers: they need no save hook. A name is at most 256 bytes and a plugin
//! has at most 1024 timers.
//!
//! Needs the permission `host:schedule/timers` and a world-aware plugin world
//! (`world-plugin` or `stateful-world-plugin`).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn begin(ctx: &mut Ctx) -> Result<(), Error> {
//!     ctx.after("start-round", 100)?;
//!     ctx.every("countdown", 20)?;
//!     Ok(())
//! }
//!
//! fn on_timer(ctx: &mut Ctx, name: &str) {
//!     if name == "start-round" {
//!         let _ = ctx.cancel("countdown");
//!     }
//! }
//! # let _ = (begin, on_timer);
//! ```

/// Who the host says sent the message of a due timer.
pub(crate) const SENDER: &str = "host:schedule/timers";

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::schedule::timers;

    impl Ctx {
        /// Runs the `#[orewyn::timer]` method once with `name`, `ticks` ticks from now.
        ///
        /// # Errors
        ///
        /// When `ticks` is 0, the name is too long, there are too many timers or the
        /// permission is missing.
        pub fn after(&mut self, name: &str, ticks: u32) -> Result<(), Error> {
            Ok(timers::after(name, ticks)?)
        }

        /// Runs the `#[orewyn::timer]` method with `name` every `ticks` ticks, the first time
        /// `ticks` ticks from now, until [`Ctx::cancel`].
        ///
        /// # Errors
        ///
        /// As [`Ctx::after`].
        pub fn every(&mut self, name: &str, ticks: u32) -> Result<(), Error> {
            Ok(timers::every(name, ticks)?)
        }

        /// Runs the `#[orewyn::timer]` method once with `name`, when a view shows what this
        /// plugin has written so far ([`crate::views`]).
        ///
        /// # Errors
        ///
        /// When the name is too long, too many names wait or the permission is missing.
        pub fn after_applied(&mut self, name: &str) -> Result<(), Error> {
            Ok(timers::after_applied(name)?)
        }

        /// Removes the timer `name`. False when there was none.
        ///
        /// # Errors
        ///
        /// When the permission is missing.
        pub fn cancel(&mut self, name: &str) -> Result<bool, Error> {
            Ok(timers::cancel(name)?)
        }
    }
}
