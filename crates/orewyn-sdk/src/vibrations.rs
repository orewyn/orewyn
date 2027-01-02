//! What happens near listeners (`host:vibrations`), as vanilla's sculk sensor,
//! shrieker, warden and allay hear it. Needs the permission `host:vibrations/read` and a
//! world-aware plugin world.
//!
//! Put a [`Listener`] in a block or in a mob that the plugin spawned. What it hears
//! arrives at `#[orewyn::heard]`, one tick for each block of distance later, while clients
//! see the particle fly. Whoever sneaks makes no steps, landings or shots, and wool keeps
//! things quiet. A listener hears nothing else while a vibration travels to it.
//!
//! Listeners stay through a trap and a hot reload that replaces the code, and go with the
//! world. A plugin that restarts sets them again.
//!
//! ```rust,ignore
//! use orewyn::vibrations::{Heard, Listener};
//!
//! fn listen(ctx: &mut orewyn::Ctx, world: orewyn::WorldHandle) -> Result<(), orewyn::Error> {
//!     ctx.set_listeners(world, &[Listener::block(1, BlockPos::new(0, 64, 0)), Listener::mob(2, 7)])
//! }
//!
//! fn heard(heard: &[Heard]) {
//!     for h in heard {
//!         let _signal = h.vibration.frequency();
//!     }
//! }
//! ```

use alloc::vec::Vec;

use orewyn_shared::world::db;
pub use orewyn_shared::world::vibrations::{
    Cause, Ear, Emitted, Heard, Listener, MAX_EMITTED, MAX_LISTEN_RANGE, MAX_LISTENERS, Vibration,
};

/// The sender of what listeners hear.
pub(crate) const SENDER: &str = "host:vibrations";

pub(crate) fn heard(bytes: &[u8]) -> Option<Vec<Heard>> {
    db::decode(bytes)
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use orewyn_shared::world::db;
    use orewyn_shared::world::vibrations::encode_listeners;

    use super::{Emitted, Listener};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::vibrations::{emit, listen};

    impl Ctx {
        /// Sets listeners in a world. A number in use replaces that listener.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a range is not 1 to
        /// [`MAX_LISTEN_RANGE`](super::MAX_LISTEN_RANGE), the plugin would have more
        /// than [`MAX_LISTENERS`](super::MAX_LISTENERS) or the permission is missing.
        pub fn set_listeners(
            &mut self,
            world: WorldHandle,
            listeners: &[Listener],
        ) -> Result<(), Error> {
            Ok(listen::set(world.to_wit(), &encode_listeners(listeners))?)
        }

        /// Makes vibrations in a world, which the listeners of all plugins hear. A
        /// teleport's is made where the player was. Needs the permission
        /// `host:vibrations/write`.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a position is not finite, the plugin would make
        /// more than [`MAX_EMITTED`](super::MAX_EMITTED) in this tick or the permission
        /// is missing.
        pub fn raise_vibrations(
            &mut self,
            world: WorldHandle,
            vibrations: &[Emitted],
        ) -> Result<(), Error> {
            Ok(emit::emit(
                world.to_wit(),
                &db::encode(&Vec::from(vibrations)),
            )?)
        }

        /// Takes listeners away by their numbers.
        ///
        /// # Errors
        ///
        /// When the permission is missing.
        pub fn remove_listeners(&mut self, ids: &[u32]) -> Result<(), Error> {
            Ok(listen::remove(&db::encode(&Vec::from(ids)))?)
        }
    }
}
