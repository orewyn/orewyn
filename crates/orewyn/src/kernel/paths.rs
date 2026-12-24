//! The path searches of `host:paths`: after the writes of a tick are published, the
//! waiting queries of each world run as pool jobs under a limit of visited nodes, and
//! the answers go to the copies that asked, which get them in the next tick
//! ([ADR i0204](../../../../docs/adr/i0204-plugins-ask-for-paths.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::db;
use orewyn_shared::world::paths::PathAnswer;

use crate::kernel::path::{PathService, query};
use crate::kernel::tick::State;
use crate::kernel::{EntityId, PATHS_SENDER};
use crate::model::HostReply;

/// The nodes that the searches of one world visit in one tick, about 3 to 6 ms of one
/// core. `ponytail:` a constant; the mob benchmarks choose a config default.
const NODES_PER_TICK: u64 = 5_000;
/// The answers that each world's cache keeps.
const CACHED: usize = 4_096;

/// Who waits for one query.
#[derive(Debug)]
struct Owner {
    plugin: String,
    from: String,
    region: u64,
    ticket: u64,
    id: u32,
    world: String,
}

/// One search service for each world, and who waits for each query.
#[derive(Debug, Default)]
pub(crate) struct Paths {
    services: BTreeMap<String, PathService>,
    /// By the number that the query has in its service, which grows with age.
    owners: BTreeMap<u64, Owner>,
    last: u64,
}

/// Answers by copy and ticket.
type Replies = BTreeMap<(String, String, u64, u64), Vec<PathAnswer>>;

impl State {
    /// Queues the new queries, runs each world's share of them and replies.
    pub(crate) fn tick_paths(&mut self) {
        let (batches, changed) = self.worlds.take_path_work();
        for (world, chunks) in changed {
            if let Some(service) = self.paths.services.get_mut(&world) {
                service.invalidate_chunks(&chunks);
            }
        }
        for batch in batches {
            let service = self
                .paths
                .services
                .entry(batch.world.clone())
                // The limit of waiting queries is per plugin, when they are asked.
                .or_insert_with(|| PathService::new(usize::MAX, CACHED));
            for (id, mut request) in batch.requests {
                self.paths.last += 1;
                request.entity = EntityId(self.paths.last);
                if service.submit(request).is_ok() {
                    let owner = Owner {
                        plugin: batch.plugin.clone(),
                        from: batch.from.clone(),
                        region: batch.region,
                        ticket: batch.ticket,
                        id,
                        world: batch.world.clone(),
                    };
                    self.paths.owners.insert(self.paths.last, owner);
                }
            }
        }
        let replies = self.search_paths();
        for ((plugin, world, region, ticket), answers) in replies {
            let reply = HostReply {
                plugin,
                world,
                region,
                ticket,
                bytes: db::encode(&answers),
            };
            self.host_reply(PATHS_SENDER, reply);
        }
    }

    fn search_paths(&mut self) -> Replies {
        let mut replies = Replies::new();
        let mut done = Vec::new();
        let (worlds, pool, chunks) = (&self.worlds, &self.pool, &self.chunks);
        let Paths {
            services, owners, ..
        } = &mut self.paths;
        services.retain(|world, service| {
            // A world that unloaded answers every query with no path.
            if worlds.row(world).is_none() {
                let gone = owners.iter().filter(|(_, o)| o.world == *world);
                done.extend(gone.map(|(&n, _)| (n, None)));
                return false;
            }
            if service.pending() > 0 {
                // The shapes that the world's blocks fall on: vanilla's also where
                // the moves of players are trusted.
                let physics = chunks
                    .get(world)
                    .and_then(|c| c.providers.physics.as_deref());
                let found = worlds.with_path_world(world, physics, |ground| {
                    service.run(ground, pool, NODES_PER_TICK)
                });
                for outcome in found.unwrap_or_default() {
                    let path = outcome.path.as_deref().map(query::found);
                    done.push((outcome.entity.0, path));
                }
            }
            true
        });
        for (number, path) in done {
            if let Some(owner) = owners.remove(&number) {
                worlds.path_answered(&owner.plugin);
                let key = (owner.plugin, owner.from, owner.region, owner.ticket);
                let answer = PathAnswer { id: owner.id, path };
                replies.entry(key).or_default().push(answer);
            }
        }
        replies
    }
}
