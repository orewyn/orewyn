//! The maps of the save (`host:maps/write`). Needs the permission `host:maps/write` and a
//! world-aware plugin world.
//!
//! The instance keeps maps, sends them to whoever holds them and marks its holders and
//! frames. It draws nothing and makes none by itself: a plugin makes a map, draws on it and
//! puts cursors on it here. A [`MapCanvas`] holds a picture across one map or a wall of
//! them.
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

mod canvas;
mod draw;
mod font;
mod palette;

pub use canvas::MapCanvas;
pub use orewyn_shared::world::maps::{Cursor, MapInfo};

/// The pixels of each side of a map.
pub const MAP_SIDE: u8 = 128;

#[cfg(orewyn_worlds)]
mod calls {

    use orewyn_shared::world::db;

    use super::{Cursor, MAP_SIDE, MapCanvas, MapInfo};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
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

        /// Draws rows of `width` pixels into a map, from the pixel `x`, `y` east and south.
        /// The drawing is saved and every holder sees it. Colours are vanilla map colours.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn dot(ctx: &mut Ctx, map: i32) -> Result<(), Error> {
        ///     ctx.set_map_pixels_for_all(map, 63, 63, 2, &[18; 4])
        /// }
        /// # let _ = dot;
        /// ```
        ///
        /// # Errors
        ///
        /// When no map has the number, it is locked, the pixels do not fit or the plugin
        /// changed maps 512 times in this tick.
        pub fn set_map_pixels_for_all(
            &mut self,
            map: i32,
            x: u8,
            y: u8,
            width: u8,
            colors: &[u8],
        ) -> Result<(), Error> {
            Ok(write::draw(map, x, y, width, colors)?)
        }

        /// Draws as [`Ctx::set_map_pixels_for_all`], over the drawing, for one player only.
        /// Nothing of it is saved, and colour 0 takes this plugin's pixel away again.
        ///
        /// # Errors
        ///
        /// As [`Ctx::set_map_pixels_for_all`], or when the handle is stale. A locked map is
        /// allowed.
        pub fn set_map_pixels(
            &mut self,
            viewer: PlayerHandle,
            map: i32,
            x: u8,
            y: u8,
            width: u8,
            colors: &[u8],
        ) -> Result<(), Error> {
            Ok(write::draw_for(viewer.to_wit(), map, x, y, width, colors)?)
        }

        /// Draws a canvas into its maps: `maps` are the numbers, row by row from the top
        /// left, one for each map of the canvas. Item frames that hold them in the same
        /// order show the picture on a wall. Holders are sent only the pixels that change.
        ///
        /// # Errors
        ///
        /// When there is not one number for each map of the canvas, or as
        /// [`Ctx::set_map_pixels_for_all`].
        pub fn set_map_canvas_for_all(
            &mut self,
            maps: &[i32],
            canvas: &MapCanvas,
        ) -> Result<(), Error> {
            let tiles = canvas.columns() * canvas.rows();
            if u32::try_from(maps.len()).ok() != Some(tiles) {
                return Err(Error::new("the canvas needs one map for each of its maps"));
            }
            for (at, &map) in (0_u32..).zip(maps) {
                let tile = canvas.tile(at % canvas.columns(), at / canvas.columns());
                self.set_map_pixels_for_all(map, 0, 0, MAP_SIDE, &tile)?;
            }
            Ok(())
        }

        /// Puts this plugin's cursors on a map for everyone, in place of those it put
        /// before. An empty list takes them away.
        ///
        /// ```
        /// use orewyn::maps::Cursor;
        /// use orewyn::prelude::*;
        ///
        /// fn mark(ctx: &mut Ctx, map: i32) -> Result<(), Error> {
        ///     let kind = "minecraft:red_x".into();
        ///     let cursor = Cursor { kind, x: 0, z: 0, rotation: 0, name: None };
        ///     ctx.set_map_cursors_for_all(map, &[cursor])
        /// }
        /// # let _ = mark;
        /// ```
        ///
        /// # Errors
        ///
        /// When no map has the number, a cursor's type, position or rotation is wrong or
        /// the plugin changed maps 512 times in this tick.
        pub fn set_map_cursors_for_all(
            &mut self,
            map: i32,
            cursors: &[Cursor],
        ) -> Result<(), Error> {
            Ok(write::cursors(map, &db::encode(&cursors.to_vec()))?)
        }

        /// Puts this plugin's cursors on a map for one player only.
        ///
        /// # Errors
        ///
        /// As [`Ctx::set_map_cursors_for_all`], or when the handle is stale.
        pub fn set_map_cursors(
            &mut self,
            viewer: PlayerHandle,
            map: i32,
            cursors: &[Cursor],
        ) -> Result<(), Error> {
            let cursors = db::encode(&cursors.to_vec());
            Ok(write::cursors_for(viewer.to_wit(), map, &cursors)?)
        }

        /// Sets whether a map marks the players who carry it and the frames that hold it.
        /// Turn it off for a picture.
        ///
        /// # Errors
        ///
        /// When no map has the number or the plugin changed maps 512 times in this tick.
        pub fn set_map_tracking(&mut self, map: i32, tracking: bool) -> Result<(), Error> {
            Ok(write::set_tracking(map, tracking)?)
        }

        /// The world, middle, scale and state of a map, `None` for a number that no map
        /// has.
        ///
        /// # Errors
        ///
        /// When the instance keeps no maps.
        pub fn map_info(&self, map: i32) -> Result<Option<MapInfo>, Error> {
            let bytes = write::info(map)?;
            db::decode(&bytes).ok_or_else(|| Error::new("the map is not readable"))
        }
    }
}
