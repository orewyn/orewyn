//! What a claimed block that a projectile hit tells its plugin, and what the plugin answers.

use orewyn_contracts::contracts::Handle;

use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;

/// A projectile that hit a claimed block.
#[derive(Debug)]
pub struct Strike {
    /// The block, as a packed position.
    pub at: u64,
    /// The side that it met, 0 (down) to 5 (east).
    pub face: u8,
    /// Where it met the block.
    pub point: [f64; 3],
    /// Its entity type without `minecraft:`.
    pub projectile: String,
    /// How fast it met the block, in blocks per tick.
    pub speed: f64,
    /// Whether it is on fire.
    pub burns: bool,
    /// Whether who shot it can change blocks.
    pub may_interact: bool,
    /// The `projectiles_can_break_blocks` rule.
    pub breaks_blocks: bool,
    /// The player who shot it, if a player did and is here.
    pub shooter: Option<Handle>,
}

/// What the core then does for the hit block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrikeOutcome {
    /// Nothing more.
    Nothing,
    /// Light the block as TNT that belongs to who shot.
    Prime,
    /// Break the block, with the loot of a block that the projectile broke.
    Break,
    /// The plugin rang a bell.
    Rang,
    /// The signal of a target that was hit.
    Signal(u8),
}

impl State {
    /// Asks the plugin of the number `owner` about a hit. Nothing where it failed: the claim
    /// holds.
    pub(crate) fn ask_strike(&mut self, world: &str, owner: u16, strike: Strike) -> StrikeOutcome {
        match self.lend(world, owner, Ask::Strike(strike)) {
            Some(Done::Strike(outcome)) => outcome,
            _ => StrikeOutcome::Nothing,
        }
    }
}
