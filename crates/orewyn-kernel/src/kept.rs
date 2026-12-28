//! The chunk tickets of the worlds: read from the save before the first tick of a world,
//! counted down, saved, and told to the regions
//! ([ADR-0321](../../../docs/adr/ADR-0321-chunk-tickets.md)).

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;
use crate::kernel::worlds::ChunkAsk;
use crate::model::Section;
use crate::model::tickets::{SavedTickets, Ticket, TicketKind};

/// How often tickets that count down are saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;

impl State {
    /// One tick of the tickets of every world.
    pub(crate) fn tick_tickets(&mut self) {
        let mut save = self.tick.is_multiple_of(SAVE_EVERY);
        for (world, chunks) in &mut self.chunks {
            read_saved(world, chunks, self.commands.tickets.get(world));
            if !self.ticking.stands() {
                chunks.expire_tickets();
            }
            save |= std::mem::take(&mut chunks.kept.fresh);
            if std::mem::take(&mut chunks.kept.moved) {
                let (mut block, mut random) = (BTreeSet::new(), BTreeSet::new());
                chunks.kept.ticking(&mut block, &mut random);
                self.activity.keep(world, block.into_iter().map(section));
                self.worlds.publish_forced(world, chunks.kept.forced());
            }
        }
        self.activity.retain_kept(|w| self.chunks.contains_key(w));
        if save {
            self.save_tickets();
        }
    }

    /// Holds a ticket of a kind that times out, for the chunk at a position.
    pub(crate) fn keep_at(&mut self, world: &str, kind: TicketKind, [x, _, z]: [f64; 3]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.keep(Ticket {
            kind,
            chunk: crate::kernel::chunks::chunk_of(x, z),
            ticks_left: kind.timeout().unwrap_or(0),
        });
    }

    /// Writes the tickets of each world that has a save and something new for it, and returns
    /// what was not written; that is tried again.
    pub(crate) fn save_tickets(&mut self) -> Vec<String> {
        let mut failed = Vec::new();
        for (world, chunks) in &mut self.chunks {
            let kept = &mut chunks.kept;
            if !(kept.unsaved || kept.times_out()) {
                continue;
            }
            let Some(saved) = self.commands.tickets.get(world) else {
                continue;
            };
            match saved.write(&kept.saved()) {
                Ok(()) => (kept.unsaved, kept.fresh) = (false, false),
                Err(e) => {
                    tracing::warn!(
                        minecraft.world.id = %world,
                        exception.message = %e,
                        "the chunk tickets were not saved"
                    );
                    kept.unsaved = true;
                    failed.push(format!("the chunk tickets of {world}"));
                }
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }
}

/// Takes the tickets that the save holds, once. A change that came first stays unsaved.
fn read_saved(world: &str, chunks: &mut WorldChunks, saved: Option<&Arc<dyn SavedTickets>>) {
    if chunks.kept.read {
        return;
    }
    chunks.kept.read = true;
    let changed = (chunks.kept.unsaved, chunks.kept.fresh);
    let tickets = saved.map(|s| s.read()).transpose().unwrap_or_else(|e| {
        tracing::warn!(
            minecraft.world.id = %world,
            exception.message = %e,
            "the chunk tickets were not read"
        );
        None
    });
    for ticket in tickets.unwrap_or_default() {
        chunks.keep(ticket);
    }
    (chunks.kept.unsaved, chunks.kept.fresh) = changed;
}

fn section(chunk: ChunkPos) -> Section {
    let block = |c: i32| f64::from(c) * 16.0;
    Section::of_block(block(chunk.x), block(chunk.z))
}

impl State {
    /// Applies what a plugin asked about one chunk.
    pub(crate) fn apply_chunk_ticket(&mut self, ask: ChunkAsk) {
        let ChunkAsk {
            plugin,
            world,
            chunk,
            kind,
            keep,
        } = ask;
        // A force loaded chunk is the world's: no book says who asked for it.
        if kind == TicketKind::Plugin {
            if keep && !(self.plugin_runs(&plugin) && self.chunks.contains_key(&world)) {
                return;
            }
            if !self
                .worlds
                .book_chunk_ticket(plugin, world.clone(), chunk, keep)
            {
                return;
            }
        }
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return;
        };
        // The save speaks first, so a chunk that it forces can be let go at once.
        read_saved(&world, chunks, self.commands.tickets.get(&world));
        if !keep {
            chunks.release(chunk, kind);
        } else if kind != TicketKind::Forced || !chunks.kept.is_forced(chunk) {
            chunks.keep(Ticket {
                kind,
                chunk,
                ticks_left: 0,
            });
        }
    }

    /// Lets go of every chunk of a plugin that stops running.
    pub(crate) fn drop_chunk_tickets_of(&mut self, plugin: &str) {
        for (world, chunk) in self.worlds.drop_chunk_tickets(|p, _| p == plugin) {
            if let Some(chunks) = self.chunks.get_mut(&world) {
                chunks.release(chunk, TicketKind::Plugin);
            }
        }
    }
}
