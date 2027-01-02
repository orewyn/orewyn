//! What `host:entities/read.mobs`, `items`, `carts`, `clouds` and `leashes` answer, as the last tick left them.

use alloc::string::String;
use alloc::vec::Vec;

use super::vec3::Vec3;

/// One loose item.
#[derive(Debug, Clone, PartialEq)]
pub struct LooseItemRow {
    /// Its UUID, which names it in the calls that take from it.
    pub uuid: u128,
    /// Where it lies.
    pub position: Vec3,
    /// Its stack, packed as [`crate::world::item_stacks`] says, in slot 0.
    pub item: Vec<u8>,
}

/// One minecart.
#[derive(Debug, Clone, PartialEq)]
pub struct CartRow {
    /// Its UUID, which names it in the calls that move it.
    pub uuid: u128,
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Its feet.
    pub position: Vec3,
    /// In blocks per tick.
    pub velocity: Vec3,
}

/// One area effect cloud.
#[derive(Debug, Clone, PartialEq)]
pub struct CloudRow {
    /// Its UUID, which names it in the call that sets its radius.
    pub uuid: u128,
    /// Its centre, at the bottom.
    pub position: Vec3,
    /// In blocks.
    pub radius: f32,
    /// The ticks until it ends by age, and none for one that never does.
    pub ticks_left: Option<u32>,
    /// Whether it is the breath of a dragon and not a potion.
    pub dragon_breath: bool,
}

/// One living mob.
#[derive(Debug, Clone, PartialEq)]
pub struct NearMobRow {
    /// Its UUID, which names it in the calls of any entity.
    pub uuid: u128,
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Its feet.
    pub position: Vec3,
    /// What it holds and wears, packed as the items of a container, by the number of the slot.
    pub items: Vec<u8>,
}

/// One end of a leash.
#[derive(Debug, Clone, PartialEq)]
pub struct LeashEndRow {
    /// Its UUID.
    pub uuid: u128,
    /// Its type, without `minecraft:`, such as `player`, `cow`, `oak_boat` or `leash_knot`.
    pub kind: String,
    /// Its feet.
    pub position: Vec3,
    /// In blocks per tick. Zero for a player, whose client moves them.
    pub velocity: Vec3,
    /// In degrees.
    pub yaw: f32,
    /// How wide its box is.
    pub width: f32,
    /// How tall its box is.
    pub height: f32,
}

/// One leash.
#[derive(Debug, Clone, PartialEq)]
pub struct LeashRow {
    /// The mob or boat that hangs on it.
    pub held: LeashEndRow,
    /// Who holds it.
    pub holder: LeashEndRow,
}
