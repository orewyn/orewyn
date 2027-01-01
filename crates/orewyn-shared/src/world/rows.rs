//! What `host:entities/read.mobs`, `items`, `carts` and `clouds` answer, as the last tick left them.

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
