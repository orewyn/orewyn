//! Temporary worlds: void, or a copy of a template; their blocks, reset and save.
//!
//! ```
//! use loam::prelude::*;
//!
//! fn arena(ctx: &mut Ctx) -> Result<WorldHandle, Error> {
//!     let options = WorldOptions::template("example:arena");
//!     let world = ctx.create_world_from("example:match-1", &options)?;
//!     let gold = ctx.block_state("minecraft:gold_block")?;
//!     ctx.set_blocks(world, &[([0, 64, 0], gold)])?;
//!     Ok(world)
//! }
//! # let _ = arena;
//! ```

use alloc::string::String;

/// What a temporary world is made of. Everything is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldOptions {
    /// `"x y z"`; empty takes the spawn point of the template, else of the default world.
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

#[cfg(loam_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::WorldOptions;
    use crate::blocks::BlockState;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::blocks::write;
    use crate::world::host::templates::write as templates;
    use crate::world::host::worlds::manage;

    impl Ctx {
        /// Creates a temporary void world; it starts at the next tick. `spawn` is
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
                &options.spawn,
                &or_empty(&options.template),
                &or_empty(&options.generator),
                &or_empty(&options.seed),
            )?))
        }

        /// Puts a copy of a template back as the template has it, at the end of the tick, and
        /// raises `loam:world/reset`. Needs `host:worlds/manage`.
        ///
        /// # Errors
        ///
        /// When the world is not a copy.
        pub fn reset_world(&mut self, world: WorldHandle) -> Result<(), Error> {
            Ok(manage::reset(world.to_wit())?)
        }

        /// Sets blocks at the end of the tick, with no block or light updates. A copy of a
        /// template loads the chunks that it needs; elsewhere a write to a chunk that is not
        /// loaded is dropped. Needs `host:blocks/write`.
        ///
        /// # Errors
        ///
        /// When the world has no chunks or a state does not exist.
        pub fn set_blocks(
            &mut self,
            world: WorldHandle,
            blocks: &[([i32; 3], BlockState)],
        ) -> Result<(), Error> {
            let positions: Vec<u8> = blocks
                .iter()
                .flat_map(|(p, _)| p.iter().flat_map(|v| v.to_le_bytes()))
                .collect();
            let states: Vec<u8> = blocks.iter().flat_map(|(_, s)| s.0.to_le_bytes()).collect();
            Ok(write::set(world.to_wit(), &positions, &states)?)
        }

        /// Saves a copy as a new template at `path`, a relative folder that holds nothing, at
        /// the end of the tick. Needs `host:templates/write`.
        ///
        /// # Errors
        ///
        /// When the world is not a copy, the ID is taken, or the path may not be written.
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
