//! Cooldowns and rate limits, measured in ticks. A plugin has no clock:
//! pass `ctx.tick()` as `now`. Both keep state in the plugin's memory, so
//! save them in a save hook if they must survive a reload ([`Cooldowns::iter`],
//! [`Cooldowns::insert`]).
//!
//! ```
//! use orewyn_kit::cooldowns::{Cooldowns, seconds};
//!
//! let mut dash: Cooldowns<u64> = Cooldowns::new();
//! assert_eq!(dash.try_use(7, 100, seconds(3)), Ok(()));
//! assert_eq!(dash.try_use(7, 120, seconds(3)), Err(40));
//! assert_eq!(dash.try_use(7, 160, seconds(3)), Ok(()));
//! ```

use alloc::collections::{BTreeMap, VecDeque};

/// Server ticks in one second at the normal tick rate.
pub const TICKS_PER_SECOND: u64 = 20;

/// `s` seconds in ticks at the normal tick rate.
#[must_use]
pub const fn seconds(s: u64) -> u64 {
    s.saturating_mul(TICKS_PER_SECOND)
}

/// One cooldown for each key, such as a player handle's ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cooldowns<K: Ord> {
    until: BTreeMap<K, u64>,
}

impl<K: Ord> Default for Cooldowns<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Ord> Cooldowns<K> {
    /// No cooldowns.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            until: BTreeMap::new(),
        }
    }

    /// Uses `key` at tick `now` if it is ready, and starts a cooldown of
    /// `ticks`.
    ///
    /// # Errors
    /// The ticks left when `key` is not ready; nothing changes then.
    pub fn try_use(&mut self, key: K, now: u64, ticks: u64) -> Result<(), u64> {
        match self.remaining(&key, now) {
            0 => {
                self.until.insert(key, now.saturating_add(ticks));
                Ok(())
            }
            left => Err(left),
        }
    }

    /// The ticks until `key` is ready; 0 when it is.
    #[must_use]
    pub fn remaining(&self, key: &K, now: u64) -> u64 {
        self.until.get(key).map_or(0, |u| u.saturating_sub(now))
    }

    /// Makes `key` ready now.
    pub fn reset(&mut self, key: &K) {
        self.until.remove(key);
    }

    /// Forgets every cooldown that has ended by `now`; call it now and then
    /// so that keys of players who left do not pile up.
    pub fn prune(&mut self, now: u64) {
        self.until.retain(|_, u| *u > now);
    }

    /// Each key with the tick its cooldown ends, in key order: what a save
    /// hook writes.
    pub fn iter(&self) -> impl Iterator<Item = (&K, u64)> {
        self.until.iter().map(|(k, u)| (k, *u))
    }

    /// Sets the tick `key`'s cooldown ends: what a restore hook reads.
    pub fn insert(&mut self, key: K, until: u64) {
        self.until.insert(key, until);
    }

    /// The number of keys held.
    #[must_use]
    pub fn len(&self) -> usize {
        self.until.len()
    }

    /// Whether no key is held.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.until.is_empty()
    }
}

/// At most `max` uses for each key in any `window` ticks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimit<K: Ord> {
    max: usize,
    window: u64,
    uses: BTreeMap<K, VecDeque<u64>>,
}

impl<K: Ord> RateLimit<K> {
    /// A limit of `max` uses in `window` ticks.
    #[must_use]
    pub const fn new(max: usize, window: u64) -> Self {
        Self {
            max,
            window,
            uses: BTreeMap::new(),
        }
    }

    /// Counts a use of `key` at tick `now` if it is under the limit.
    /// Returns whether the use was allowed.
    pub fn try_use(&mut self, key: K, now: u64) -> bool {
        let window = self.window;
        let uses = self.uses.entry(key).or_default();
        while uses
            .front()
            .is_some_and(|t| now.saturating_sub(*t) >= window)
        {
            uses.pop_front();
        }
        if uses.len() >= self.max {
            return false;
        }
        uses.push_back(now);
        true
    }

    /// The uses `key` has left at tick `now`.
    #[must_use]
    pub fn left(&self, key: &K, now: u64) -> usize {
        let used = self.uses.get(key).map_or(0, |u| {
            u.iter()
                .filter(|t| now.saturating_sub(**t) < self.window)
                .count()
        });
        self.max.saturating_sub(used)
    }

    /// Forgets the keys with no use inside the window at `now`.
    pub fn prune(&mut self, now: u64) {
        let window = self.window;
        self.uses
            .retain(|_, u| u.back().is_some_and(|t| now.saturating_sub(*t) < window));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_use_changes_nothing() {
        let mut c = Cooldowns::new();
        assert_eq!(c.try_use("dash", 0, 10), Ok(()));
        assert_eq!(c.try_use("dash", 5, 100), Err(5));
        assert_eq!(c.remaining(&"dash", 10), 0);
    }

    #[test]
    fn prune_and_reset() {
        let mut c = Cooldowns::new();
        c.insert(1, 10);
        c.insert(2, 30);
        c.prune(20);
        assert_eq!(c.iter().collect::<alloc::vec::Vec<_>>(), [(&2, 30)]);
        c.reset(&2);
        assert!(c.is_empty());
    }

    #[test]
    fn rate_limit_slides() {
        let mut r = RateLimit::new(2, 20);
        assert!(r.try_use('p', 0));
        assert!(r.try_use('p', 5));
        assert!(!r.try_use('p', 19));
        assert_eq!(r.left(&'p', 19), 0);
        assert!(r.try_use('p', 20));
        assert_eq!(r.left(&'q', 20), 2);
        r.prune(100);
        assert_eq!(r.left(&'p', 100), 2);
    }

    #[test]
    fn huge_ticks_saturate() {
        let mut c = Cooldowns::new();
        assert_eq!(c.try_use(0, u64::MAX - 1, 10), Ok(()));
        assert_eq!(c.remaining(&0, u64::MAX - 1), 1);
        assert_eq!(seconds(u64::MAX), u64::MAX);
    }
}
