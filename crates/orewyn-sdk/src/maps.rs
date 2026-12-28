//! The maps of the save (`host:maps/write`). Needs the permission `host:maps/write` and a
//! world-aware plugin world.
//!
//! The instance keeps maps, sends them to whoever holds them and marks its holders and
//! frames. It draws nothing and makes none by itself: a plugin that gives players a new map
//! for an empty one does both here.
//!
//! ```
//! use orewyn::nbt_data::Tag;
//! use orewyn::prelude::*;
//!
//! fn give_map(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let world = ctx.world_of(player)?;
//!     let id = ctx.create_map(world, 0, 0, 0)?;
//!     let map = Item::new("filled_map").component("minecraft:map_id", Tag::Int(id));
//!     ctx.give_items(player, &[map])
//! }
//! # let _ = give_map;
//! ```

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::maps::write;

    impl Ctx {
        /// Makes a blank map of a world and returns its number. It covers the cell of
        /// `scale`, 0 to 4, that holds the block `x`, `z`.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the scale is over 4, the instance keeps no maps or
        /// the plugin made 64 maps in this tick.
        pub fn create_map(
            &mut self,
            world: WorldHandle,
            x: i32,
            z: i32,
            scale: u8,
        ) -> Result<i32, Error> {
            Ok(write::create(world.to_wit(), x, z, scale)?)
        }
    }
}
