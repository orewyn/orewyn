//! The mobs that are left without a mind because theirs traps, and when each is tried again.

use std::collections::BTreeMap;

// Waits are counted in ticks, not by the clock, so that a replay does the same.
const FIRST_WAIT: u64 = 20;
const LONGEST_WAIT: u64 = 60 * 20;

#[derive(Debug)]
struct Left {
    again: u64,
    wait: u64,
}

/// The broken mobs of one provider, by their numbers.
#[derive(Debug, Default)]
pub(super) struct Broken(BTreeMap<u64, Left>);

/// What to do with a mob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
    /// It is asked with the others.
    Together,
    /// Its wait is over: it is asked alone, so that it cannot take others with it.
    Alone,
    /// It stands still.
    Wait,
}

impl Broken {
    pub(super) fn turn(&self, mob: u64, now: u64) -> Turn {
        match self.0.get(&mob) {
            None => Turn::Together,
            Some(left) if left.again <= now => Turn::Alone,
            Some(_) => Turn::Wait,
        }
    }

    /// The mind of `mob` trapped alone. Returns whether this is the first time.
    pub(super) fn trapped(&mut self, mob: u64, now: u64) -> bool {
        let first = !self.0.contains_key(&mob);
        let wait = self
            .0
            .get(&mob)
            .map_or(FIRST_WAIT, |left| (left.wait * 2).min(LONGEST_WAIT));
        self.0.insert(
            mob,
            Left {
                again: now + wait,
                wait,
            },
        );
        first
    }

    /// The mind of `mob` answered again.
    pub(super) fn healed(&mut self, mob: u64) {
        self.0.remove(&mob);
    }
}

#[cfg(test)]
mod tests {
    use super::{Broken, Turn};

    #[test]
    fn the_waits_grow_up_to_a_minute() {
        let mut broken = Broken::default();
        let mut now = 0;
        let mut waits = Vec::new();
        for _ in 0..9 {
            broken.trapped(7, now);
            let start = now;
            while broken.turn(7, now) == Turn::Wait {
                now += 1;
            }
            waits.push((now - start) / 20);
        }
        assert_eq!(waits, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
        broken.healed(7);
        assert_eq!(broken.turn(7, now), Turn::Together);
    }
}
