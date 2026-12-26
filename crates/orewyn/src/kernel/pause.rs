//! `pause-when-empty-seconds`: the worlds stand still while nobody is online.

use crate::kernel::split::{Part, Split};
use crate::kernel::tick::State;

const TICKS_PER_SECOND: u64 = 20;

/// What the settings of the worlds keep between ticks.
#[derive(Debug, Default)]
pub(crate) struct PlayState {
    /// Ticks since a player was last online.
    empty_ticks: u64,
    /// Whether the worlds stood still in the last tick.
    paused: bool,
    /// Whether the simulation distance changed since the start.
    pub(crate) distance_changed: bool,
    /// The players whose queue has not taken the view distance.
    pub(crate) view_due: std::collections::BTreeSet<crate::kernel::store::EntityId>,
    /// The players who float, and for how many ticks.
    pub(crate) floating: std::collections::BTreeMap<crate::kernel::store::EntityId, u32>,
}

impl State {
    /// Whether the worlds stand still in this tick. Saves them as they stop,
    /// as vanilla does.
    pub(crate) fn pause(&mut self) -> bool {
        let seconds = u64::from(self.commands.access.live().world.pause_when_empty_seconds());
        if seconds == 0 || !self.players.is_empty() {
            self.play.empty_ticks = 0;
            self.play.paused = false;
            return false;
        }
        self.play.empty_ticks = self.play.empty_ticks.saturating_add(1);
        let paused = self.play.empty_ticks >= seconds.saturating_mul(TICKS_PER_SECOND);
        if paused && !self.play.paused && self.autosaves() {
            self.save_all();
        }
        self.play.paused = paused;
        paused
    }

    /// Keeps the delays of scheduled ticks while the blocks stand still.
    pub(crate) fn skip_block_ticks(&mut self) {
        self.chunks.values_mut().for_each(|c| c.ticks.skip());
    }
}

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field must say how it splits"
)]
impl Split for PlayState {
    fn split(&mut self, part: &Part) -> Self {
        let Self {
            // Whether the instance is paused is decided on the tick thread.
            empty_ticks,
            paused,
            distance_changed,
            view_due,
            floating,
        } = self;
        Self {
            empty_ticks: *empty_ticks,
            paused: *paused,
            distance_changed: *distance_changed,
            view_due: view_due.split(part),
            floating: floating.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            empty_ticks: _,
            paused: _,
            distance_changed,
            view_due,
            floating,
        } = other;
        self.distance_changed |= distance_changed;
        self.view_due.join(view_due);
        self.floating.join(floating);
    }
}
