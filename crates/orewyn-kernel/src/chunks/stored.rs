//! Loading chunks that no player is near, so that a plugin's write reaches what storage holds.

use orewyn_shared::world::ChunkPos;

use super::entry::Entry;
use super::world::WorldChunks;
use super::writes::square;
use crate::kernel::tick::pool::Pool;

impl WorldChunks {
    /// Loads these chunks and their neighbours, which light needs, and lets each leave again
    /// after `worlds.unload-delay` ticks, saved if it changed.
    // ponytail: the tick waits for the load. Upgrade path: tickets that answer in a later tick.
    pub(crate) fn load_stored(&mut self, pool: &Pool, chunks: &[ChunkPos]) {
        if !self.writes_storage() {
            return;
        }
        let due = self.tick + self.settings.unload_delay;
        for pos in chunks.iter().flat_map(|at| square(*at, 1)) {
            self.entries.entry(pos).or_insert_with(|| {
                self.unloaded.push(pos);
                self.leaving.insert((due, pos));
                Entry {
                    leaves_at: due,
                    ..Entry::default()
                }
            });
        }
        self.load(pool);
    }
}
