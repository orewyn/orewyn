//! Saved worlds: worlds that a plugin creates, which outlast a restart.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! fn island(ctx: &mut Ctx) -> Result<WorldHandle, Error> {
//!     let name = "example:island";
//!     if ctx.saved_worlds()?.iter().any(|w| w == name) {
//!         return ctx.load_world(name);
//!     }
//!     ctx.create_saved_world(name, &SavedWorldOptions::default())
//! }
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! # const _: fn(&mut Ctx) -> Result<WorldHandle, Error> = island;
//! ```

use alloc::string::String;

/// What a new saved world is made of. Everything is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedWorldOptions {
    /// `"x y z"`. Empty takes the spawn point of the default world.
    pub spawn: String,
    /// The generator of its chunks. Without one the world is empty.
    pub generator: Option<String>,
    /// The seed for the generator, written as in the config.
    pub seed: Option<String>,
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;
    use alloc::vec::Vec;

    use super::SavedWorldOptions;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::position::spawn_of;
    use crate::world::host::saved_worlds::{delete, manage};

    impl Ctx {
        /// Creates a saved world and loads it. It starts at the next tick. `name` is
        /// `namespace:name` without `/`. Needs `host:saved-worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the name is taken, the generator does not exist, or the instance holds as many
        /// worlds as `worlds.max` or `worlds.max-saved` allow.
        pub fn create_saved_world(
            &mut self,
            name: &str,
            options: &SavedWorldOptions,
        ) -> Result<WorldHandle, Error> {
            let or_empty = |v: &Option<String>| v.clone().unwrap_or_default();
            Ok(WorldHandle::from_wit(manage::create(
                name,
                spawn_of(&options.spawn)?,
                &or_empty(&options.generator),
                &or_empty(&options.seed),
            )?))
        }

        /// Loads a saved world. It starts at the next tick. Unload it with
        /// [`Ctx::unload_world`]. Needs `host:saved-worlds/manage`.
        ///
        /// # Errors
        ///
        /// When there is no such saved world, or it is loaded.
        pub fn load_world(&mut self, name: &str) -> Result<WorldHandle, Error> {
            Ok(WorldHandle::from_wit(manage::load(name)?))
        }

        /// Copies a saved world to a new one, which is not loaded, at the end of the tick.
        /// Needs `host:saved-worlds/manage`.
        ///
        /// # Errors
        ///
        /// When there is no such source, or the target is taken.
        pub fn copy_world(&mut self, source: &str, target: &str) -> Result<(), Error> {
            Ok(manage::copy(source, target)?)
        }

        /// The names of all saved worlds, loaded or not. Needs `host:saved-worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the instance cannot answer.
        pub fn saved_worlds(&mut self) -> Result<Vec<String>, Error> {
            Ok(manage::all()?.lines().map(String::from).collect())
        }

        /// Deletes a saved world and its files at the end of the tick. A loaded one is unloaded
        /// first. This cannot be undone. Needs `host:saved-worlds/delete`.
        ///
        /// # Errors
        ///
        /// When there is no such saved world.
        pub fn delete_saved_world(&mut self, name: &str) -> Result<(), Error> {
            Ok(delete::delete_world(name)?)
        }
    }
}
