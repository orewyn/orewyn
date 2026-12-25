//! The chunks that plugins keep loaded (`keep-chunk` of `host:worlds/manage`):
//! who holds which ([ADR i0521](../../../../../docs/adr/i0521-world-and-chunk-events.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ChunkPos;

use super::{Op, Sender, Worlds, lock_err};
use crate::plugin::contracts::Handle;

/// The most chunks that one plugin keeps, over all worlds, as many as one
/// `/forceload` takes.
pub(crate) const MAX_PLUGIN_TICKETS: usize = 256;

type Chunks = BTreeSet<(String, ChunkPos)>;

/// A plugin copy, as plugin, world and region.
type CopyId = (String, String, u64);

/// Who holds which chunk. The kernel changes `held` between calls, so every
/// copy of a tick reads the same.
#[derive(Debug, Default)]
pub(super) struct TicketBooks {
    /// The chunks of each plugin, as world and position.
    held: BTreeMap<String, Chunks>,
    /// What each copy, as plugin, world and region, asked for in this tick.
    /// A copy sees its own requests only, so threads decide nothing.
    asked: BTreeMap<CopyId, BTreeMap<(String, ChunkPos), bool>>,
}

impl TicketBooks {
    /// Forgets the requests of a tick, which the kernel is about to apply.
    pub(super) fn forget_asked(&mut self) {
        self.asked.clear();
    }

    /// Whether the plugin, with what this copy asked for, may hold `at` too.
    fn room(&self, copy: &CopyId, at: &(String, ChunkPos)) -> bool {
        let mut held = self.held.get(&copy.0).cloned().unwrap_or_default();
        for (chunk, keep) in self.asked.get(copy).into_iter().flatten() {
            if *keep {
                held.insert(chunk.clone());
            } else {
                held.remove(chunk);
            }
        }
        held.len() < MAX_PLUGIN_TICKETS || held.contains(at)
    }
}

fn refused() -> String {
    format!("a plugin keeps at most {MAX_PLUGIN_TICKETS} chunks")
}

impl Worlds {
    /// Asks to keep or let go of a chunk, at the end of the tick.
    ///
    /// # Errors
    ///
    /// The handle is not a world, the position is outside the world, or the
    /// plugin holds as many chunks as it may.
    pub(crate) fn chunk_ticket(
        &self,
        by: &Sender<'_>,
        world: Handle,
        [x, z]: [i32; 2],
        keep: bool,
    ) -> Result<(), String> {
        /// The last chunk inside the border that vanilla allows.
        const EDGE: u32 = 30_000_000 / 16;
        // A world created in this tick counts, as for a move.
        let world = self
            .handles
            .resolve_world(world)
            .ok_or("not a live world handle")?;
        if x.unsigned_abs() > EDGE || z.unsigned_abs() > EDGE {
            return Err(format!("chunk {x} {z} is outside the world"));
        }
        let chunk = ChunkPos { x, z };
        let at = (world.clone(), chunk);
        let copy = (
            by.plugin.to_owned(),
            by.world.unwrap_or_default().to_owned(),
            by.region,
        );
        {
            let mut books = self.tickets.lock().map_err(|_| lock_err())?;
            if keep && !books.room(&copy, &at) {
                return Err(refused());
            }
            books.asked.entry(copy).or_default().insert(at, keep);
        }
        let op = Op::ChunkTicket {
            plugin: by.plugin.to_owned(),
            world,
            chunk,
            keep,
        };
        self.push(by, op)
    }

    /// Books one asked change. Returns whether the chunk gained its first
    /// holder or lost its last one.
    pub(crate) fn book_chunk_ticket(
        &self,
        plugin: String,
        world: String,
        chunk: ChunkPos,
        keep: bool,
    ) -> bool {
        let Ok(mut books) = self.tickets.lock() else {
            return false;
        };
        let at = (world, chunk);
        let full = books
            .held
            .get(&plugin)
            .is_some_and(|held| held.len() >= MAX_PLUGIN_TICKETS && !held.contains(&at));
        // Several copies of one plugin can pass the check of the call together.
        if keep && full {
            tracing::warn!(plugin.id = %plugin, "a chunk was not kept: {}", refused());
            return false;
        }
        let others = books
            .held
            .iter()
            .any(|(p, held)| *p != plugin && held.contains(&at));
        let held = books.held.entry(plugin).or_default();
        let changed = if keep {
            held.insert(at)
        } else {
            held.remove(&at)
        };
        changed && !others
    }

    /// Takes away the tickets that `gone` picks by plugin and world, and
    /// returns the chunks that nothing holds any more.
    pub(crate) fn drop_chunk_tickets(
        &self,
        gone: impl Fn(&str, &str) -> bool,
    ) -> BTreeSet<(String, ChunkPos)> {
        let Ok(mut books) = self.tickets.lock() else {
            return BTreeSet::new();
        };
        let mut dropped = BTreeSet::new();
        for (plugin, held) in &mut books.held {
            held.retain(|at| {
                let goes = gone(plugin, &at.0);
                if goes {
                    dropped.insert(at.clone());
                }
                !goes
            });
        }
        books.held.retain(|_, held| !held.is_empty());
        dropped.retain(|at| !books.held.values().any(|held| held.contains(at)));
        dropped
    }
}
