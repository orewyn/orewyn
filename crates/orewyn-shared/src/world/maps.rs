//! The bytes of `host:maps`: the cursors that a plugin puts on a map and what it reads
//! about one.

use alloc::string::String;

use crate::world::db::records;

/// One cursor of a map, as a plugin gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    /// The ID of the map decoration type, such as `minecraft:red_x`.
    pub kind: String,
    /// Half pixels from the middle, -128 (west) to 127.
    pub x: i32,
    /// Half pixels from the middle, -128 (north) to 127.
    pub z: i32,
    /// Sixteenths of a turn from south, 0 to 15.
    pub rotation: u8,
    /// The text under it.
    pub name: Option<String>,
}

/// What a plugin reads about a map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapInfo {
    /// The world that the map shows.
    pub world: String,
    /// The block in the middle.
    pub x: i32,
    /// The block in the middle.
    pub z: i32,
    /// Each pixel covers `1 << scale` blocks a side.
    pub scale: u8,
    /// Whether the drawing never changes again.
    pub locked: bool,
    /// Whether it marks players and frames.
    pub tracking: bool,
}

records! {
    Cursor { kind, x, z, rotation, name }
    MapInfo { world, x, z, scale, locked, tracking }
}
