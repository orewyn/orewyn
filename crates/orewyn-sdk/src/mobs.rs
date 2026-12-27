//! Mobs of your own. A mob is an entity that the plugin spawns ([`crate::Ctx::spawn_entity`]) and
//! runs. It looks like a vanilla type and does what its goals or its brain say.
//!
//! | Part | What gives it |
//! |---|---|
//! | What it chooses | [`goals`] or [`brain`], the engine that the vanilla mobs run, inside the plugin |
//! | What it sees | [`crate::Ctx::sense`] ([`crate::sensors`]) |
//! | How it gets there | [`crate::Ctx::find_paths`] ([`crate::paths`]), then [`Walk`] |
//! | How it moves | [`crate::Ctx::drive_mobs`], on `vanilla:physics` |
//! | Where it is | [`crate::Ctx::entities`], all mobs of a world in one call |
//!
//! A world moves its mobs only when its config names `physics = "vanilla:physics"`, and
//! only the types that walk in vanilla, the bee and the fish. A bee also flies: follow a
//! path of [`crate::paths::PathMode::Fly`] with [`Walk::fly`], and hover with
//! [`Drive::HOVER`]. A fish swims: follow a path of [`crate::paths::PathMode::Swim`] with
//! [`Walk::swim`], and stay with [`Drive::AFLOAT`].
//!
//! ```
//! use orewyn::mobs::{MobDrive, Walk};
//! use orewyn::prelude::*;
//!
//! fn step(ctx: &mut Ctx, world: WorldHandle, walk: &mut Walk) -> Result<(), Error> {
//!     if let Some(state) = ctx.entity(world, 1)? {
//!         let (yaw, drive) = walk
//!             .steer(state.position.into(), 0.4, 0.25)
//!             .unwrap_or((state.rotation.yaw, Default::default()));
//!         ctx.drive_mobs(world, &[MobDrive { number: 1, yaw, drive }])?;
//!     }
//!     Ok(())
//! }
//! # let _ = step;
//! ```

pub use orewyn_shared::ai::{AiRandom, Walk, block_of, brain, goals};
pub use orewyn_shared::world::mobs::{MAX_DRIVE, MobDrive, MobState};
pub use orewyn_shared::world::physics::Drive;
pub use orewyn_shared::world::ticks::TickRandom;

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use orewyn_shared::world::db;

    use super::{MobDrive, MobState};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::entities::{read, write};

    impl Ctx {
        /// Steers many of the mobs of the plugin in one call. Each drive holds until the next one
        /// for its mob. The host skips a number with no entity and a type that does not walk. A
        /// type that neither flies nor swims ignores [`Drive::flight`](super::Drive::flight). Needs
        /// `host:entities/write`.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a number is not one that a mob has
        /// ([`crate::mobs::MAX_DRIVE`]) or the permission is missing.
        pub fn drive_mobs(&mut self, world: WorldHandle, drives: &[MobDrive]) -> Result<(), Error> {
            let bytes = db::encode(&Vec::from(drives));
            Ok(write::drive(world.to_wit(), &bytes)?)
        }

        /// Reads every entity of this plugin in a world in one call, by number, as the
        /// last tick left them: place, velocity, health and components. It costs one
        /// call for any number of mobs, so a plugin that runs many reads them here
        /// and steers them with [`Ctx::drive_mobs`]. Needs `host:entities/read`.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn count(ctx: &mut Ctx, world: WorldHandle) -> Result<usize, Error> {
        ///     let hurt = ctx.entities(world)?;
        ///     Ok(hurt.iter().filter(|m| m.health.is_some_and(|h| h < 5.0)).count())
        /// }
        /// # let _ = count;
        /// ```
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn entities(&mut self, world: WorldHandle) -> Result<Vec<MobState>, Error> {
            let bytes = read::entities(world.to_wit())?;
            db::decode(&bytes).ok_or_else(|| Error::new("the entities are not readable"))
        }
    }
}
