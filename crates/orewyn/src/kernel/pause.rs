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
            return false;
        }
        self.empty_ticks = self.empty_ticks.saturating_add(1);
        let after = seconds.saturating_mul(TICKS_PER_SECOND);
        if self.empty_ticks == after && self.commands.access.live().world.autosave() {
            self.save_all();
        }
        self.empty_ticks >= after
    }

    /// Keeps the delays of scheduled ticks while the blocks stand still.
    pub(crate) fn skip_block_ticks(&mut self) {
        self.chunks.values_mut().for_each(|c| c.ticks.skip());
    }
}
