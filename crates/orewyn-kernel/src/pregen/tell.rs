//! What a run says of itself, to plugins and to management clients.

use std::time::Duration;

use crate::kernel::pregen::Active;
use crate::model::Notice;
use crate::model::operations::RunProgress;

/// The shortest time between two progress notifications of a run.
const TELL_EVERY: Duration = Duration::from_secs(5);

impl Active {
    pub(crate) fn row(&self, world: &str) -> RunProgress {
        RunProgress {
            world: world.to_owned(),
            done: self.done,
            total: self.run.area.count(),
            missing: self.missing(),
            paused: self.run.paused,
        }
    }

    pub(crate) fn ended(&self, world: &str, cancelled: bool) -> Notice {
        Notice::Pregenerated {
            run: self.row(world),
            cancelled,
        }
    }

    /// The progress notification that is due: none while nothing more is done, and none
    /// soon after the last one.
    pub(super) fn news(&mut self, world: &str) -> Option<Notice> {
        let recent = self
            .told
            .is_some_and(|(at, done)| done == self.done || self.time.since(at) < TELL_EVERY);
        if recent || self.done == 0 {
            return None;
        }
        self.told = Some((self.time.now(), self.done));
        Some(Notice::Pregenerating(self.row(world)))
    }
}
