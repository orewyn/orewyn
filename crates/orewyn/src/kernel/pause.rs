//! `pause-when-empty-seconds`: the worlds stand still while nobody is online.

use crate::kernel::tick::State;

const TICKS_PER_SECOND: u64 = 20;

impl State {
    /// Whether the worlds stand still in this tick. Saves them as they stop,
    /// as vanilla does.
    pub(crate) fn pause(&mut self) -> bool {
        let seconds = u64::from(self.commands.access.live().world.pause_when_empty_seconds());
        if seconds == 0 || !self.players.is_empty() {
            self.empty_ticks = 0;
            self.paused = false;
            return false;
        }
        self.empty_ticks = self.empty_ticks.saturating_add(1);
        let paused = self.empty_ticks >= seconds.saturating_mul(TICKS_PER_SECOND);
        if paused && !self.paused && self.autosaves() {
            self.save_all();
        }
        self.paused = paused;
        paused
    }

    /// Keeps the delays of scheduled ticks while the blocks stand still.
    pub(crate) fn skip_block_ticks(&mut self) {
        self.chunks.values_mut().for_each(|c| c.ticks.skip());
    }
}
