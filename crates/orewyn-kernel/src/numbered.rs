//! Numbers that each world gives to what it spawns. A world counts alone, so that what it
//! spawns does not depend on what another world spawned first.

use std::collections::BTreeMap;

use crate::kernel::split::{Part, Split};

/// How many things of one sort each world has made. The count of a world that unloaded stays,
/// so that a world of the same ID does not number the same again.
#[derive(Debug, Default)]
pub(crate) struct Numbered(BTreeMap<String, u64>);

impl Numbered {
    /// Counts the next thing of `world` and returns its number, from 1.
    pub(crate) fn next(&mut self, world: &str) -> u64 {
        if let Some(made) = self.0.get_mut(world) {
            *made += 1;
            return *made;
        }
        self.0.insert(world.to_owned(), 1);
        1
    }

    /// The number of the last thing of `world`, 0 before the first.
    pub(crate) fn last(&self, world: &str) -> u64 {
        self.0.get(world).copied().unwrap_or(0)
    }
}

/// The count of a world goes with the world.
impl Split for Numbered {
    fn split(&mut self, part: &Part) -> Self {
        Self(self.0.split(part))
    }

    fn join(&mut self, other: Self) {
        self.0.join(other.0);
    }
}
