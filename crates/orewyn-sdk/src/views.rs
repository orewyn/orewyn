//! The view of the instance that a handler reads (`host:views/read`). You can call it in
//! decide. Needs the permission `host:views/read` and a world-aware plugin world.
//!
//! All reads of one handler come from one view: what it read first still holds, whatever the
//! instance does meanwhile. The settings files of the plugin, its database and the progress
//! of players are not part of a view. They are read as they are now.
//!
//! [`Ctx::move_to_latest_view`](crate::Ctx) moves to the newest one, and
//! `Ctx::keep_view` keeps one for the handlers that follow.
//!
//! A write does not show in the view that the handler reads. `Ctx::after_applied` (with the
//! permission `host:schedule/timers`) runs the `#[orewyn::timer]` method once a view shows
//! what the plugin wrote.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn freeze_the_arena(ctx: &mut Ctx) -> Result<(), Error> {
//!     // Read this arena as it is now, also in later handlers.
//!     ctx.keep_view("arena-lost")?;
//!     Ok(())
//! }
//!
//! fn on_timer(ctx: &mut Ctx, name: &str) {
//!     if name == "arena-lost" {
//!         // The kept view held too much memory: this handler reads the newest one.
//!         ctx.move_to_latest_view();
//!     }
//! }
//! # let _ = (freeze_the_arena, on_timer);
//! ```

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::views::read;

    impl Ctx {
        /// The number of the view that this handler reads. A later view has a higher one. It is
        /// 0 when the host refuses the call.
        #[must_use]
        pub fn view_number(&self) -> u64 {
            read::number().unwrap_or(0)
        }

        /// Moves to the newest view, keeps none, and returns its number. 0 when the host
        /// refuses the call.
        pub fn move_to_latest_view(&mut self) -> u64 {
            read::latest().unwrap_or(0)
        }

        /// Keeps the view of this handler for the handlers that follow, until
        /// [`Ctx::move_to_latest_view`]. A view that alone holds more than
        /// `plugin-limits.view-memory-mib` is taken away, and the `#[orewyn::timer]` method
        /// gets `lost`.
        ///
        /// # Errors
        ///
        /// When `lost` is too long or the permission is missing.
        pub fn keep_view(&mut self, lost: &str) -> Result<u64, Error> {
            Ok(read::keep(lost)?)
        }
    }
}
