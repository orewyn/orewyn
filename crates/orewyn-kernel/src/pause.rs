//! `pause-when-empty-seconds`: the worlds stand still while nobody is online.

use crate::kernel::due::Held;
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
    /// Whether a player was online at the end of the last tick.
    pub(crate) online: bool,
    /// Whether the simulation distance changed since the start.
    pub(crate) distance_changed: bool,
    /// The settings that players' queues have not taken.
    pub(crate) due: std::collections::BTreeSet<(crate::kernel::store::EntityId, Held)>,
    /// What waits for room in the queue of a client that is behind, oldest first.
    pub(crate) behind: std::collections::BTreeMap<
        crate::kernel::store::EntityId,
        std::collections::VecDeque<crate::model::PlayerCommand>,
    >,
    /// The players who float, and for how long.
    pub(crate) floating:
        std::collections::BTreeMap<crate::kernel::store::EntityId, crate::kernel::flight::Float>,
    /// The players whose view distance is not the instance's.
    pub(crate) views: crate::kernel::chunks::Views,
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
            online,
            distance_changed,
            due,
            behind,
            floating,
            views,
        } = self;
        Self {
            empty_ticks: *empty_ticks,
            paused: *paused,
            online: *online,
            distance_changed: *distance_changed,
            due: due.split(part),
            behind: behind.split(part),
            floating: floating.split(part),
            views: views.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self {
            empty_ticks: _,
            paused: _,
            online: _,
            distance_changed,
            due,
            behind,
            floating,
            views,
        } = other;
        self.distance_changed |= distance_changed;
        self.due.join(due);
        self.behind.join(behind);
        self.floating.join(floating);
        self.views.join(views);
    }
}
