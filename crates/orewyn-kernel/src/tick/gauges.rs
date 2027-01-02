//! What the kernel publishes for operators after a tick and after a reload.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::kernel::entities::Role;
use crate::kernel::routes::Routes;
use crate::kernel::stats::Gauges;
use crate::kernel::tick::State;

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

impl State {
    /// The sizes of the instance, for the metrics.
    pub(crate) fn publish_gauges(&mut self) {
        let mobs = count(self.entities.all.count(Role::Mob));
        self.stats.set_gauges(Gauges {
            players: count(self.players.len()),
            chunks: count(
                self.chunks
                    .values()
                    .map(crate::kernel::chunks::WorldChunks::len)
                    .sum(),
            ),
            entities: count(self.store.entities().len()),
            mobs,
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
    /// Makes the tables of the loaded plugins again.
    pub(crate) fn route(&mut self) {
        // A kernel without plugins starts no thread for them.
        let threads = (!self.slots.is_empty())
            .then(|| self.pool.plugins())
            .flatten();
        let threads = threads.as_ref();
        let routes = Routes::build(&self.catalog, &mut self.slots, &mut self.store, threads);
        self.routes = Arc::new(routes);
        for slot in &mut self.slots {
            slot.report_traps(&self.trapped);
        }
        self.route_claims();
    }

    /// Takes the claims of the plugins, and makes the table of each world again with them.
    /// At once, so that no start is read with the numbers of the plugins before.
    fn route_claims(&mut self) {
        self.claims.update(&self.slots.iter());
        self.worlds.set_composters_claimed(self.claims.composters());
        for chunks in self.chunks.values_mut() {
            self.claims.apply(chunks);
        }
    }
}
