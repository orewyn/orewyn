//! Temporary worlds: void, or a copy of a template. Also their reset and save.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! fn arena(ctx: &mut Ctx) -> Result<WorldHandle, Error> {
//!     let options = WorldOptions::template("example:arena");
//!     let world = ctx.create_world_from("example:match-1", &options)?;
//!     let gold = ctx.block_state("minecraft:gold_block")?;
//!     ctx.set_blocks(world, &[([0, 64, 0], gold)], false)?;
//!     Ok(world)
//! }
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! # const _: fn(&mut Ctx) -> Result<WorldHandle, Error> = arena;
//! ```

use alloc::string::String;

/// What a temporary world is made of. Everything is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldOptions {
    /// `"x y z"`. Empty takes the spawn point of the template, else of the default world.
    pub spawn: String,
    /// The template that the world is a copy of.
    pub template: Option<String>,
    /// The generator of the chunks outside the template.
    pub generator: Option<String>,
    /// The seed for the generator, written as in the config.
    pub seed: Option<String>,
}

impl WorldOptions {
    /// A copy of a template.
    #[must_use]
    pub fn template(id: &str) -> Self {
        Self {
            template: Some(id.into()),
            ..Self::default()
        }
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::WorldOptions;
    use crate::ChunkPos;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::position::spawn_of;
    use crate::world::host::templates::write as templates;
    use crate::world::host::worlds::manage;

    impl Ctx {
        /// Creates a temporary void world. It starts at the next tick. `spawn` is
        /// `"x y z"`, or empty for the spawn of the default world. Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the name is taken or the spawn does not parse.
        pub fn create_world(&mut self, name: &str, spawn: &str) -> Result<WorldHandle, Error> {
            let options = WorldOptions {
                spawn: spawn.into(),
                ..WorldOptions::default()
            };
            self.create_world_from(name, &options)
        }

        /// Creates a temporary world from a template, a generator, or both. It starts at the
        /// next tick. Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the name is taken, or the template or generator does not exist.
        pub fn create_world_from(
            &mut self,
            name: &str,
            options: &WorldOptions,
        ) -> Result<WorldHandle, Error> {
            let or_empty = |v: &Option<alloc::string::String>| v.clone().unwrap_or_default();
            Ok(WorldHandle::from_wit(manage::create(
                name,
                spawn_of(&options.spawn)?,
                &or_empty(&options.template),
                &or_empty(&options.generator),
                &or_empty(&options.seed),
            )?))
        }

        /// Puts a copy of a template back as the template has it, at the end of the tick, and
        /// raises `orewyn:world/reset`. Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the world is not a copy.
        pub fn reset_world(&mut self, world: WorldHandle) -> Result<(), Error> {
            Ok(manage::reset(world.to_wit())?)
        }

        /// Keeps a chunk, by its chunk coordinates, loaded and ticking with no
        /// player near it, from the end of the tick. The ticket is not saved, and
        /// goes when the plugin is turned off or the world unloads. A plugin holds
        /// at most 256. Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the world is gone, or the plugin holds as many chunks as it is allowed to.
        pub fn keep_chunk(
            &mut self,
            world: WorldHandle,
            at: impl Into<ChunkPos>,
        ) -> Result<(), Error> {
            let ChunkPos { x, z } = at.into();
            Ok(manage::keep_chunk(world.to_wit(), x, z)?)
        }

        /// Lets go of a chunk that [`Ctx::keep_chunk`] holds, at the end of the tick.
        /// Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the world is gone.
        pub fn release_chunk(
            &mut self,
            world: WorldHandle,
            at: impl Into<ChunkPos>,
        ) -> Result<(), Error> {
            let ChunkPos { x, z } = at.into();
            Ok(manage::release_chunk(world.to_wit(), x, z)?)
        }

        /// Force loads a chunk, by its chunk coordinates, at the end of the tick, as
        /// `/forceload add` does. Unlike [`Ctx::keep_chunk`], the chunk belongs to the world.
        /// It is saved with the world and stays when the plugin is turned off. A plugin has
        /// no limit of them. [`Ctx::forced_chunks`] lists them. Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the world is gone, or the chunk is outside the world.
        pub fn add_forced_chunk(
            &mut self,
            world: WorldHandle,
            at: impl Into<ChunkPos>,
        ) -> Result<(), Error> {
            let ChunkPos { x, z } = at.into();
            Ok(manage::add_forced_chunk(world.to_wit(), x, z)?)
        }

        /// Ends the force loading of a chunk at the end of the tick, as `/forceload remove`
        /// does, whoever asked for it. Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the world is gone, or the chunk is outside the world.
        pub fn remove_forced_chunk(
            &mut self,
            world: WorldHandle,
            at: impl Into<ChunkPos>,
        ) -> Result<(), Error> {
            let ChunkPos { x, z } = at.into();
            Ok(manage::remove_forced_chunk(world.to_wit(), x, z)?)
        }

        /// Saves a copy as a new template at `path` under `exports/`, which holds nothing, at the
        /// end of the tick. It has the format of the copy's template: a folder for Anvil, a
        /// file for Polar. Needs `host:templates/write`.
        ///
        /// # Errors
        ///
        /// When the world is not a copy, the ID is taken, or the path must not be written.
        pub fn save_template(
            &mut self,
            world: WorldHandle,
            id: &str,
            path: &str,
        ) -> Result<(), Error> {
            Ok(templates::save_template(world.to_wit(), id, path)?)
        }
    }
}
