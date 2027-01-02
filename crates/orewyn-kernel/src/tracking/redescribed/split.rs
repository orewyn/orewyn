//! How the redescribed split by world.

use super::Redescribed;
use crate::kernel::split::{Part, Split, rows};

impl Split for Redescribed {
    fn split(&mut self, part: &Part) -> Self {
        let Self { queued, now } = self;
        Self {
            queued: rows(queued, |(id, _)| part.has(*id)),
            now: rows(now, |(id, _)| part.has(*id)),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { queued, now } = other;
        self.queued.extend(queued);
        self.now.extend(now);
    }
}
