//! What a world does with its steps and reads between two ticks, so that a step that becomes
//! ready there does not wait for a tick
//! ([ADR-2777](../../../../../docs/adr/ADR-2777-chunk-steps-are-taken-in-between-ticks.md)).

use crate::kernel::chunks::world::WorldChunks;
use crate::kernel::replay::ChunkJobs;
use crate::kernel::tick::pool::Pool;

impl WorldChunks {
    /// Applies the reads that have come back and the finished steps, then hands out the ready
    /// ones, and returns what it did. A replay passes what the recording did here.
    pub(crate) fn advance_between(
        &mut self,
        pool: &Pool,
        recorded: Option<ChunkJobs>,
    ) -> ChunkJobs {
        if !self.settings.beside_ticks {
            return ChunkJobs::default();
        }
        // The log and the script of the tick stay as they are.
        let tick = std::mem::take(&mut self.flights.log);
        if let Some(jobs) = recorded {
            let next = self.loads.swap_script(Some(jobs.loaded.clone()));
            self.take_loads(pool);
            self.loads.restore_script(next);
            self.follow(pool, jobs);
        } else {
            self.take_loads(pool);
            let finished = self.flights.take_finished();
            self.flights.finished_between += finished.len();
            self.take_in(finished);
            self.hand_out(pool);
        }
        std::mem::replace(&mut self.flights.log, tick)
    }
}
