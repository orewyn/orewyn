//! The random numbers a mob's choices read. One seeded source for each mob keeps a replay equal.

use crate::world::ticks::TickRandom;

/// A source of the random numbers that the AI reads.
pub trait AiRandom {
    /// A number from 0 to `bound` - 1. The number is 0 for a bound of 0.
    fn below(&mut self, bound: u32) -> u32;
}

impl AiRandom for TickRandom {
    fn below(&mut self, bound: u32) -> u32 {
        self.next_below(bound)
    }
}
