//! The wait for the next egg, as `Chicken.aiStep`: 5 to 10 minutes, for a grown one.

use orewyn_shared::world::ticks::TickRandom;

/// The shortest wait in ticks, and how much longer it may be.
const WAIT: u32 = 6_000;

/// The ticks until the next egg.
#[derive(Debug)]
pub(super) struct Lay {
    left: u32,
}

impl Lay {
    pub(super) fn new(random: &mut TickRandom) -> Self {
        Self { left: wait(random) }
    }

    /// One tick of a grown one. Returns whether it lays an egg in it.
    pub(super) fn tick(&mut self, random: &mut TickRandom) -> bool {
        self.left -= 1;
        let due = self.left == 0;
        if due {
            self.left = wait(random);
        }
        due
    }
}

fn wait(random: &mut TickRandom) -> u32 {
    WAIT + random.next_below(WAIT)
}
