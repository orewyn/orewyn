//! What the kernel publishes for operators after a tick and after a reload.

use std::collections::BTreeSet;

use crate::kernel::entities::saving::is_mob;
use crate::kernel::routes::Routes;
use crate::kernel::stats::Gauges;
use crate::kernel::tick::State;

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl State {
    /// The sizes of the instance, for the metrics.
    pub(crate) fn publish_gauges(&self) {
        self.stats.set_gauges(Gauges {
            players: count(self.players.len()),
            chunks: count(
                self.chunks
                    .values()
                    .map(crate::kernel::chunks::WorldChunks::len)
                    .sum(),
            ),
            entities: count(self.store.entities().len()),
            mobs: count(
                self.entities
                    .all
                    .values()
                    .filter(|e| e.kind.info().is_some_and(|k| is_mob(k.name)))
                    .count(),
            ),
        });
    }

    /// The plugins in the schedule, for crash reports.
    pub(crate) fn publish_plugins(&mut self) {
        let ids: BTreeSet<String> = self.slots.iter().map(|s| s.id().to_string()).collect();
        self.stats.set_plugins(ids.into_iter().collect());
        self.publish_running();
        self.work_out_critical();
    }
}

impl State {
    /// Makes the table of the loaded plugins again.
    pub(crate) fn route(&mut self) {
        // A kernel without plugins starts no thread for them.
        let threads = (!self.slots.is_empty())
            .then(|| self.pool.plugins())
            .flatten();
        let threads = threads.as_ref();
        self.routes = Routes::build(&self.catalog, &mut self.slots, &mut self.store, threads);
        for slot in &mut self.slots {
            slot.report_traps(&self.trapped);
        }
    }
}
