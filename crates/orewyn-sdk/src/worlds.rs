//! Looking up worlds, and moving players between them
//! (`world-plugin` or `stateful-world-plugin`).

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;
    use alloc::vec::Vec;

    use crate::ChunkPos;
    use crate::Vec3;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::world::host::worlds::{manage, read};

    impl Ctx {
        /// Looks up a world by name.
        ///
        /// # Errors
        ///
        /// When the world does not exist or the permission is missing.
        pub fn world(&self, name: &str) -> Result<WorldHandle, Error> {
            Ok(WorldHandle::from_wit(read::lookup(name)?))
        }

        /// The ID of the default world, which the config sets as `[worlds] default`.
        /// Players join it. Needs `host:worlds/read`.
        ///
        /// # Errors
        ///
        /// When the permission is missing.
        pub fn default_world(&self) -> Result<String, Error> {
            Ok(read::default_world()?)
        }

        /// The force loaded chunks of a world, in the order of `/forceload query`, as of the
        /// last tick. [`Ctx::add_forced_chunk`] and `/forceload` add to them. Needs
        /// `host:worlds/read`.
        ///
        /// # Errors
        ///
        /// When the handle is not a live world handle.
        pub fn forced_chunks(&self, world: WorldHandle) -> Result<Vec<ChunkPos>, Error> {
            let lines = read::forced_chunks(world.to_wit())?;
            let chunk = |line: &str| {
                let (x, z) = line.split_once(' ')?;
                Some(ChunkPos {
                    x: x.parse().ok()?,
                    z: z.parse().ok()?,
                })
            };
            Ok(lines.lines().filter_map(chunk).collect())
        }

        /// The time of day of a world in ticks, counted over all days: 0 is
        /// sunrise and one day is 24000.
        ///
        /// # Errors
        ///
        /// When the handle is not a live world handle.
        pub fn world_time(&self, world: WorldHandle) -> Result<u64, Error> {
            Ok(read::time(world.to_wit())?)
        }

        /// The ticks that a world has run, as `/time query gametime` answers. Needs
        /// `host:worlds/read`.
        ///
        /// # Errors
        ///
        /// When the handle is not a live world handle.
        pub fn game_time(&self, world: WorldHandle) -> Result<u64, Error> {
            Ok(read::game_time(world.to_wit())?)
        }

        /// The seed of a world, as `/seed` answers. Needs `host:worlds/read`.
        ///
        /// # Errors
        ///
        /// When the handle is not a live world handle.
        pub fn seed(&self, world: WorldHandle) -> Result<i64, Error> {
            Ok(read::seed(world.to_wit())?)
        }

        /// The world that a player is in. Needs `host:worlds/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn world_of(&self, player: PlayerHandle) -> Result<WorldHandle, Error> {
            Ok(WorldHandle::from_wit(read::world_of(player.to_wit())?))
        }

        /// The number of players in a world. Needs `host:worlds/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn player_count(&self, world: WorldHandle) -> Result<u32, Error> {
            Ok(read::player_count(world.to_wit())?)
        }

        /// Unloads a temporary world. Its players go to the default world.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the world is not temporary.
        pub fn unload_world(&mut self, world: WorldHandle) -> Result<(), Error> {
            Ok(manage::unload(world.to_wit())?)
        }

        /// Moves a player to a world. The client shows it after this tick.
        ///
        /// # Errors
        ///
        /// When a handle is stale.
        pub fn move_player(
            &mut self,
            player: PlayerHandle,
            world: WorldHandle,
        ) -> Result<(), Error> {
            Ok(manage::move_player(player.to_wit(), world.to_wit())?)
        }

        /// Moves a player to a position of a world, which can be the one the player is in.
        ///
        /// # Errors
        ///
        /// When a handle is stale.
        pub fn move_player_to(
            &mut self,
            player: PlayerHandle,
            world: WorldHandle,
            at: impl Into<Vec3>,
        ) -> Result<(), Error> {
            let Vec3 { x, y, z } = at.into();
            Ok(manage::move_player_to(
                player.to_wit(),
                world.to_wit(),
                x,
                y,
                z,
            )?)
        }

        /// As [`Self::move_player_to`], with no loading screen. The screen still shows
        /// when the world is of another dimension type.
        ///
        /// # Errors
        ///
        /// When a handle is stale.
        pub fn move_player_seamlessly(
            &mut self,
            player: PlayerHandle,
            world: WorldHandle,
            at: impl Into<Vec3>,
        ) -> Result<(), Error> {
            let Vec3 { x, y, z } = at.into();
            Ok(manage::move_player_seamlessly(
                player.to_wit(),
                world.to_wit(),
                x,
                y,
                z,
            )?)
        }
    }
}
