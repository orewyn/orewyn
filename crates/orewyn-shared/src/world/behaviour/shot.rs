//! What a projectile does to the block that it hits.

use crate::world::ticks::Reaction;

use super::{BlockView, Pos};

/// What a block is told of the projectile that hit it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitBy<'a> {
    /// Its entity type without `minecraft:`, such as `arrow`.
    pub kind: &'a str,
    /// Whether it is on fire.
    pub burns: bool,
    /// How fast it met the block, in blocks per tick.
    pub speed: f64,
    /// Whether who shot it can change the block: a mob cannot while `mob_griefing` is off.
    pub may_interact: bool,
    /// The `projectiles_can_break_blocks` rule.
    pub breaks_blocks: bool,
}

/// Part of [`super::BlockBehaviour`].
pub trait TakesHits {
    /// What the block at `pos` does when a projectile hits it. TNT that it primes belongs to
    /// who shot, and what it breaks drops its loot as broken by an entity.
    fn projectile_struck(&self, _view: &dyn BlockView, _pos: Pos, _by: &HitBy<'_>) -> Reaction {
        Reaction::default()
    }
}
