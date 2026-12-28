//! Counts the inhabited time of the chunks that may spawn mobs, as vanilla does.

use crate::kernel::tick::State;

/// How often the time is counted. The local difficulty takes 3,600,000 ticks to grow, so
/// a count a second is as good as one a tick, and costs a twentieth.
const EVERY: u64 = 20;

impl State {
    pub(crate) fn tick_inhabited(&mut self) {
        if !self.tick.is_multiple_of(EVERY) {
            return;
        }
        let players = self.players_who_count();
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        for world in worlds {
            let near = players
                .get(&world)
                .map(|feet| self.spawn_chunks(&world, feet));
            if let Some(chunks) = self.chunks.get_mut(&world) {
                chunks.inhabit(&near.unwrap_or_default(), EVERY);
                self.worlds
                    .publish_inhabited(&world, chunks.inhabited_times());
            }
        }
    }
}
