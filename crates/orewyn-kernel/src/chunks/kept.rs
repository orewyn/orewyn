//! The tickets of a world: chunks that `/forceload`, portals and thrown ender
//! pearls keep loaded and ticking with
//! no player near them ([ADR-0321](../../../../docs/adr/ADR-0321-chunk-tickets.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::tickets::Shape;
use super::world::WorldChunks;
use super::writes::square;
use crate::model::tickets::{Ticket, TicketKind};

/// The tickets of one world.
// ponytail: their chunks queue by the distance to the ticket, so they load before most of a
// joining player's view. Upgrade path: queue them by the distance to the nearest viewer.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "four independent facts")]
pub(crate) struct Kept {
    /// The ticks left of each ticket; 0 for a kind with no timeout.
    all: BTreeMap<(ChunkPos, TicketKind), u64>,
    /// How many requests for chunks there were, which orders the steps that write neighbours.
    pub(super) requests: u64,
    /// Whether the save was asked for its tickets.
    pub(crate) read: bool,
    /// Whether the save lacks a change.
    pub(crate) unsaved: bool,
    /// Whether a change waits for its first write. A write that failed waits for the next
    /// change, the next periodic save or the shutdown, not for the next tick.
    pub(crate) fresh: bool,
    /// Whether a ticket came or went since the regions last heard.
    pub(crate) moved: bool,
    /// The chunks that load for the entities that are in them.
    pub(super) strays: BTreeSet<ChunkPos>,
    /// The points that get a ticket back once their chunk has loaded.
    pub(super) owed: BTreeMap<ChunkPos, Vec<Pos>>,
    /// The claimed points whose block went, until the mobs that held them forget them.
    pub(super) lost: Vec<Pos>,
    /// The chunks that load for the structure starts that they hold.
    pub(super) starts: BTreeSet<ChunkPos>,
}

impl Kept {
    /// Marks the save as stale, for a kind that it keeps.
    fn changed(&mut self, kind: TicketKind) {
        if kind.saved() {
            self.unsaved = true;
            self.fresh = true;
        }
    }

    /// Every ticket.
    pub(crate) fn tickets(&self) -> Vec<Ticket> {
        let ticket = |(&(chunk, kind), &ticks_left)| Ticket {
            kind,
            chunk,
            ticks_left,
        };
        self.all.iter().map(ticket).collect()
    }

    /// The tickets that the save keeps.
    pub(crate) fn saved(&self) -> Vec<Ticket> {
        let mut tickets = self.tickets();
        tickets.retain(|t| t.kind.saved());
        tickets
    }

    /// The forced chunks, in vanilla's order: by z, then by x as an unsigned number.
    pub(crate) fn forced(&self) -> Vec<ChunkPos> {
        let mut out: Vec<ChunkPos> = self
            .all
            .keys()
            .filter(|(_, kind)| *kind == TicketKind::Forced)
            .map(|&(chunk, _)| chunk)
            .collect();
        out.sort_by_key(|c| (c.z, c.x.cast_unsigned()));
        out
    }

    pub(crate) fn is_forced(&self, chunk: ChunkPos) -> bool {
        self.all.contains_key(&(chunk, TicketKind::Forced))
    }

    /// Whether a saved ticket counts down, so that the save goes stale by itself.
    pub(crate) fn times_out(&self) -> bool {
        self.all
            .keys()
            .any(|(_, kind)| kind.saved() && kind.timeout().is_some())
    }

    /// Adds to the chunks that run scheduled ticks, and to those that also get random ticks.
    pub(crate) fn ticking(&self, block: &mut BTreeSet<ChunkPos>, random: &mut BTreeSet<ChunkPos>) {
        for &(chunk, kind) in self.all.keys() {
            block.extend(square(chunk, kind.block_radius().into()));
            random.extend(square(chunk, kind.random_radius().into()));
        }
    }

    /// The tickets that are held, in order.
    pub(crate) fn held(&self) -> impl Iterator<Item = (ChunkPos, TicketKind)> {
        self.all.keys().copied()
    }

    /// Whether no chunk is kept.
    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

impl WorldChunks {
    /// Holds a ticket. One that is held already starts its time again.
    pub(crate) fn keep(&mut self, ticket: Ticket) {
        self.keep_all([ticket]);
    }

    /// Force loads chunks, and returns those that were not force loaded before.
    pub(crate) fn force(&mut self, chunks: impl IntoIterator<Item = ChunkPos>) -> Vec<ChunkPos> {
        let new: Vec<ChunkPos> = (chunks.into_iter())
            .filter(|chunk| !self.kept.is_forced(*chunk))
            .collect();
        self.keep_all(new.iter().map(|&chunk| Ticket {
            kind: TicketKind::Forced,
            chunk,
            ticks_left: 0,
        }));
        new
    }

    /// Holds tickets that came together. Their chunks are one request, so their writing steps
    /// run side by side
    /// ([ADR-2774](../../../../docs/adr/ADR-2774-tickets-added-together-are-one-request.md)).
    pub(crate) fn keep_all(&mut self, tickets: impl IntoIterator<Item = Ticket>) {
        let mut added = Vec::new();
        for ticket in tickets {
            let Ticket {
                kind,
                chunk,
                ticks_left,
            } = ticket;
            let new = self.kept.all.insert((chunk, kind), ticks_left);
            self.kept.changed(kind);
            if new.is_none() {
                added.push((chunk, kind));
            }
        }
        if !added.is_empty() {
            self.kept.moved = true;
            self.add_tickets(&added);
        }
    }

    /// Counts the chunks of these tickets as wanted, and places them as one request.
    fn add_tickets(&mut self, tickets: &[(ChunkPos, TicketKind)]) {
        let mut needed = Vec::new();
        for &(chunk, kind) in tickets {
            let shape = Shape::new(&self.pipeline, kind.loaded_radius().into());
            needed.extend(self.count_shape(chunk, &shape));
        }
        self.place(needed);
    }

    /// Lets a ticket go; whether it was held.
    pub(crate) fn release(&mut self, chunk: ChunkPos, kind: TicketKind) -> bool {
        if self.kept.all.remove(&(chunk, kind)).is_none() {
            return false;
        }
        self.kept.changed(kind);
        self.kept.moved = true;
        let shape = Shape::new(&self.pipeline, kind.loaded_radius().into());
        self.remove_shape(chunk, &shape);
        true
    }

    /// Counts the chunks of every ticket again, after the chunks were dropped.
    pub(super) fn recount_tickets(&mut self) {
        self.kept.strays.clear();
        self.kept.starts.clear();
        let held: Vec<_> = self.kept.all.keys().copied().collect();
        self.add_tickets(&held);
    }

    /// Counts one tick off the tickets that time out, and lets go of those that have none left.
    pub(crate) fn expire_tickets(&mut self) {
        let mut over = Vec::new();
        for (&(chunk, kind), left) in &mut self.kept.all {
            if kind.timeout().is_some() {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    over.push((chunk, kind));
                }
            }
        }
        for (chunk, kind) in over {
            self.release(chunk, kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pearl_ticket_shares_a_chunk_with_a_forced_one_and_is_not_saved() {
        let mut kept = Kept::default();
        let chunk = ChunkPos { x: 1, z: 2 };
        kept.all.insert((chunk, TicketKind::EnderPearl), 40);
        assert!(!kept.times_out());
        kept.all.insert((chunk, TicketKind::Forced), 0);
        assert_eq!(kept.tickets().len(), 2);
        let kinds: Vec<TicketKind> = kept.saved().iter().map(|t| t.kind).collect();
        assert_eq!(kinds, [TicketKind::Forced]);
    }
}
