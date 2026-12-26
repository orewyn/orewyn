//! A player's fishing line, as plugins read it and as they bait it
//! ([ADR-0583](../../../../docs/adr/ADR-0583-plugins-run-fishing.md)).

use super::item::ItemStack;

/// The bobber of a player, as of the start of a tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FishingLine {
    /// Where the bobber is.
    pub position: [f64; 3],
    /// Its velocity in blocks per tick.
    pub velocity: [f64; 3],
    /// The share of its block that water fills around it; 0 out of water.
    pub depth: f64,
    /// Whether it lies on the ground.
    pub on_ground: bool,
    /// The level of Lure of the rod.
    pub lure: i32,
    /// The level of Luck of the Sea of the rod.
    pub luck: i32,
    /// Whether a bite is on.
    pub biting: bool,
}

/// What a plugin hangs on a line as it marks a bite: the reel brings it up.
#[derive(Debug, Clone, PartialEq)]
pub struct Baited {
    /// The stacks that fly to the player.
    pub catch: Vec<ItemStack>,
    /// The experience points that come with them.
    pub experience: u32,
    /// The durability that the reel costs the rod.
    pub wear: u32,
}
