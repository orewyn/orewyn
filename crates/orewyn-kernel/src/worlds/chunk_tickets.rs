//! The chunks that plugins keep loaded (`keep-chunk` of `host:worlds/manage`):
//! who holds which ([ADR-0368](../../../../docs/adr/ADR-0368-world-and-chunk-events.md)),
//! and the chunks that they force load, which belong to the world
//! ([ADR-0812](../../../../docs/adr/ADR-0812-plugins-force-load-chunks.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use super::{Op, Sender, Worlds, lock_err};
use crate::model::tickets::TicketKind;
use orewyn_contracts::contracts::Handle;

/// The most chunks that one plugin keeps, over all worlds, as many as one
/// `/forceload` takes.
pub(crate) const MAX_PLUGIN_TICKETS: usize = 256;

type Chunks = BTreeSet<(String, ChunkPos)>;

/// What a plugin asks about one chunk.
#[derive(Debug)]
pub struct ChunkAsk {
    /// The plugin that asks.
    pub plugin: String,
    /// The world ID.
    pub world: String,
    /// The chunk.
    pub chunk: ChunkPos,
    /// [`TicketKind::Plugin`] for a chunk that the plugin holds, [`TicketKind::Forced`]
    /// for a force loaded one.
    pub kind: TicketKind,
    /// Whether to keep it.
    pub keep: bool,
}

/// Who holds which chunk. The kernel changes `held` between calls, so every
/// plugin of a tick reads the same.
#[derive(Debug, Default)]
pub(super) struct TicketBooks {
    /// The chunks of each plugin, as world and position.
    held: BTreeMap<String, Chunks>,
    /// What each plugin asked for in this tick. A plugin sees its own requests only, so
    /// threads decide nothing.
    asked: Asked,
    /// Those that the kernel has taken and no view shows yet.
    taken: Asked,
}

type Asked = BTreeMap<String, BTreeMap<(String, ChunkPos), bool>>;

impl TicketBooks {
    /// The kernel takes the requests, which it is about to apply.
    pub(super) fn take_asked(&mut self) {
        for (plugin, asked) in std::mem::take(&mut self.asked) {
            self.taken.entry(plugin).or_default().extend(asked);
        }
    }

    pub(super) fn forget_taken(&mut self) {
        self.taken.clear();
    }

    /// Whether the plugin, with what it asked for, may hold `at` too.
    fn room(&self, plugin: &str, at: &(String, ChunkPos)) -> bool {
        let mut held = self.held.get(plugin).cloned().unwrap_or_default();
        let waiting = [&self.taken, &self.asked].map(|asked| asked.get(plugin));
        for (chunk, keep) in waiting.into_iter().flatten().flatten() {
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
    /// The world ID and the chunk of a request. A world created in this tick counts, as
    /// for a move.
    fn chunk_of(&self, world: Handle, [x, z]: [i32; 2]) -> Result<(String, ChunkPos), String> {
        /// The last chunk inside the border that vanilla allows.
        const EDGE: u32 = 30_000_000 / 16;
        let world = self.world_id(world)?;
        if x.unsigned_abs() > EDGE || z.unsigned_abs() > EDGE {
            return Err(format!("chunk {x} {z} is outside the world"));
        }
        Ok((world, ChunkPos { x, z }))
    }

    /// Asks to force load a chunk, or to end that, at the end of the tick.
    ///
    /// # Errors
    ///
    /// The handle is not a world, or the position is outside the world.
    pub fn forced_chunk(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: [i32; 2],
        keep: bool,
    ) -> Result<(), String> {
        let (world, chunk) = self.chunk_of(world, at)?;
        let ask = ChunkAsk {
            plugin: by.plugin.to_owned(),
            world,
            chunk,
            kind: TicketKind::Forced,
            keep,
        };
        self.push(by, Op::ChunkTicket(ask))
    }

    /// Gives plugins the force loaded chunks of a world.
    pub(crate) fn publish_forced(&self, world: &str, chunks: Vec<ChunkPos>) {
        let changed = self.forced.read().is_ok_and(|all| {
            all.get(world)
                .map_or(!chunks.is_empty(), |old| **old != *chunks)
        });
        if changed && let Ok(mut all) = self.forced.write() {
            all.insert(world.to_owned(), chunks.into());
        }
    }

    /// The force loaded chunks of a world, as of the last tick.
    pub fn forced_chunks(&self, world: &str) -> Arc<[ChunkPos]> {
        let all = self.forced.read().ok();
        all.and_then(|all| all.get(world).cloned())
            .unwrap_or_default()
    }

    /// Asks to keep or let go of a chunk, at the end of the tick.
    ///
    /// # Errors
    ///
    /// The handle is not a world, the position is outside the world, or the
    /// plugin holds as many chunks as it may.
    pub fn chunk_ticket(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: [i32; 2],
        keep: bool,
    ) -> Result<(), String> {
        let (world, chunk) = self.chunk_of(world, at)?;
        let at = (world.clone(), chunk);
        {
            let mut books = self.tickets.lock().map_err(|_| lock_err())?;
            if keep && !books.room(by.plugin, &at) {
                return Err(refused());
            }
            books
                .asked
                .entry(by.plugin.to_owned())
                .or_default()
                .insert(at, keep);
        }
        let ask = ChunkAsk {
            plugin: by.plugin.to_owned(),
            world,
            chunk,
            kind: TicketKind::Plugin,
            keep,
        };
        self.push(by, Op::ChunkTicket(ask))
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
