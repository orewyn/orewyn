//! A schedule: the activity of each time of day, as a timeline track of vanilla 26.4.1.

use alloc::vec::Vec;

/// The ticks of a day.
const DAY: i64 = 24_000;

/// Keyframes over one day. Each one holds until the next. The last one holds over midnight.
#[derive(Debug, Clone)]
pub struct Schedule<A> {
    frames: Vec<(u32, A)>,
}

impl<A: Copy> Schedule<A> {
    /// A schedule of `(time of day, activity)` keyframes, in any order.
    #[must_use]
    pub fn new(mut frames: Vec<(u32, A)>) -> Self {
        frames.sort_by_key(|(at, _)| *at);
        Self { frames }
    }

    /// The activity at a day time. `None` is for a schedule with no keyframe.
    #[must_use]
    pub fn at(&self, day_time: i64) -> Option<A> {
        let now = day_time.rem_euclid(DAY);
        let past = self
            .frames
            .iter()
            .rev()
            .find(|(at, _)| i64::from(*at) <= now);
        past.or_else(|| self.frames.last())
            .map(|(_, activity)| *activity)
    }
}
