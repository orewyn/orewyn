//! How the tags split by world.

use super::Tags;
use crate::kernel::split::{Part, Split};

impl Split for Tags {
    fn split(&mut self, part: &Part) -> Self {
        let Self { held, changed } = self;
        Self {
            held: held.split(part),
            changed: changed.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { held, changed } = other;
        self.held.join(held);
        self.changed.join(changed);
    }
}
