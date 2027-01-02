//! Counts the inhabited time of the chunks that may spawn mobs, as vanilla does.

use super::reach::Lists;
use crate::kernel::tick::State;

/// How often the time is counted. The local difficulty takes 3,600,000 ticks to grow, so
/// a count a second is as good as one a tick, and costs a twentieth.
const EVERY: u64 = 20;

impl State {
    pub(crate) fn tick_inhabited(&mut self) {
        if !self.tick.is_multiple_of(EVERY) {
            return;
        }
        let mut scratch = std::mem::take(&mut self.spawning);
        self.players_who_count(&mut scratch.players);
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        let Lists { reach, chunks, .. } = &mut scratch.lists;
        for world in worlds {
            let feet = scratch.players.get(&world).map_or(&[][..], Vec::as_slice);
            self.spawn_chunks(&world, feet, reach, chunks);
            if let Some(loaded) = self.chunks.get_mut(&world) {
                loaded.inhabit(chunks, EVERY);
                self.worlds
                    .publish_inhabited(&world, loaded.inhabited_times());
            }
        }
        self.spawning = scratch;
    }
}
