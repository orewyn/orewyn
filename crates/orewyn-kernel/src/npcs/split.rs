//! How the NPCs split by world.

use super::Npcs;
use crate::kernel::split::{Part, Split};

impl Split for Npcs {
    fn split(&mut self, part: &Part) -> Self {
        Self(self.0.split(part))
    }

    fn join(&mut self, other: Self) {
        self.0.join(other.0);
    }
}
