//! The chunk tickets of the worlds: read from the save before the first tick of a world,
//! counted down, saved, and told to the regions
//! ([ADR i0415](../../../docs/adr/i0415-chunk-tickets.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;

use crate::kernel::tick::State;
use crate::model::Section;
use crate::model::tickets::{Ticket, TicketKind};

/// How often tickets that count down are saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;

impl State {
    /// One tick of the tickets of every world.
    pub(crate) fn tick_tickets(&mut self) {
        let mut save = self.tick.is_multiple_of(SAVE_EVERY);
        for (world, chunks) in &mut self.chunks {
            if !chunks.kept.read {
                chunks.kept.read = true;
                let saved = self.commands.tickets.get(world);
                let tickets = saved.map(|s| s.read()).transpose().unwrap_or_else(|e| {
                    tracing::warn!("the chunk tickets of `{world}` were not read: {e}");
                    None
                });
                for ticket in tickets.unwrap_or_default() {
                    chunks.keep(ticket);
                }
                (chunks.kept.unsaved, chunks.kept.fresh) = (false, false);
            }
            chunks.expire_tickets();
            save |= std::mem::take(&mut chunks.kept.fresh);
            if std::mem::take(&mut chunks.kept.moved) {
                let (mut block, mut random) = (BTreeSet::new(), BTreeSet::new());
                chunks.kept.ticking(&mut block, &mut random);
                self.parts.keep(world, block.into_iter().map(section));
            }
        }
        self.parts.retain_kept(|w| self.chunks.contains_key(w));
        if save {
            self.save_tickets();
        }
    }

    /// Holds the ticket of a portal that someone came out of at a position.
    pub(crate) fn keep_portal(&mut self, world: &str, [x, _, z]: [f64; 3]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let kind = TicketKind::Portal;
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
            match saved.write(&kept.tickets()) {
                Ok(()) => (kept.unsaved, kept.fresh) = (false, false),
                Err(e) => {
                    tracing::warn!("the chunk tickets of `{world}` were not saved: {e}");
                    kept.unsaved = true;
                    failed.push(format!("the chunk tickets of {world}"));
                }
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }
}

fn section(chunk: ChunkPos) -> Section {
    let block = |c: i32| f64::from(c) * 16.0;
    Section::of_block(block(chunk.x), block(chunk.z))
}
