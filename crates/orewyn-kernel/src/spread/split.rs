//! How the searches for a spawn split by world.

use super::Spread;
use crate::kernel::split::{Part, Split};

impl Split for Spread {
    fn split(&mut self, part: &Part) -> Self {
        let Self { joined, searches } = self;
        Self {
            joined: joined.split(part),
            searches: searches.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { joined, searches } = other;
        self.joined.join(joined);
        self.searches.join(searches);
    }
}
