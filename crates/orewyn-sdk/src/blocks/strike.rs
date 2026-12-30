//! A projectile that hit a claimed block (claim `projectile-hit`).

use alloc::string::String;

use crate::Vec3;
use crate::handles::PlayerHandle;

/// What `#[orewyn::struck]` is told of the projectile that hit the block.
#[derive(Debug, Clone, PartialEq)]
pub struct Strike {
    /// The side that it met: down, up, north, south, west, east.
    pub face: u8,
    /// Where it met the block.
    pub point: Vec3,
    /// Its entity type without `minecraft:`, such as `arrow`.
    pub projectile: String,
    /// How fast it met the block, in blocks per tick.
    pub speed: f64,
    /// Whether it is on fire.
    pub burns: bool,
    /// Whether who shot it can change blocks: a mob cannot while `mob_griefing` is off.
    pub may_interact: bool,
    /// The game rule `projectiles_can_break_blocks`.
    pub breaks_blocks: bool,
    /// The player who shot it, if a player did and is here.
    pub shooter: Option<PlayerHandle>,
}

/// What the core then does for the hit block, which only it can do in the shooter's name.
// closed: the core does one of these for a hit, and the rest is the plugin's own writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StrikeOutcome {
    /// Nothing more.
    #[default]
    Nothing,
    /// Light the block as TNT that belongs to who shot.
    Prime,
    /// Break the block, with the loot of a block that the projectile broke.
    Break,
    /// The plugin rang a bell: count it for the player who shot.
    Rang,
    /// The signal (1 to 15) of a target that was hit: count it for the player who shot.
    Signal(u8),
}
