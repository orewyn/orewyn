//! `pause-when-empty-seconds`: the worlds stand still while nobody is online.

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
