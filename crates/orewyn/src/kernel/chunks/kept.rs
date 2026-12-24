//! The tickets of a world: chunks that `/forceload` and portals keep loaded and ticking with
//! no player near them ([ADR i0415](../../../../docs/adr/i0415-chunk-tickets.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::ChunkPos;

use super::tickets::Shape;
use super::world::WorldChunks;
use crate::model::tickets::{Ticket, TicketKind};

/// The tickets of one world.
// ponytail: their chunks queue by the distance to the ticket, so they load before most of a
// joining player's view. Upgrade path: queue them by the distance to the nearest viewer.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "four independent facts")]
pub(crate) struct Kept {
    /// The ticks left of each ticket; 0 for a kind with no timeout.
    all: BTreeMap<(ChunkPos, u8), (TicketKind, u64)>,
    /// Whether the save was asked for its tickets.
    pub(crate) read: bool,
    /// Whether the save lacks a change.
    pub(crate) unsaved: bool,
    /// Whether a change waits for its first write. A write that failed waits for the next
    /// change, the next periodic save or the shutdown, not for the next tick.
    pub(crate) fresh: bool,
    /// Whether a ticket came or went since the regions last heard.
    pub(crate) moved: bool,
}

impl Kept {
    fn changed(&mut self) {
        self.unsaved = true;
        self.fresh = true;
    }

    /// Every ticket, as it is saved.
    pub(crate) fn tickets(&self) -> Vec<Ticket> {
        let ticket = |(&(chunk, _), &(kind, ticks_left))| Ticket {
            kind,
            chunk,
            ticks_left,
        };
        self.all.iter().map(ticket).collect()
    }

    /// The forced chunks, in vanilla's order: by z, then by x as an unsigned number.
    pub(crate) fn forced(&self) -> Vec<ChunkPos> {
        let forced = self.all.values().zip(self.all.keys());
        let mut out: Vec<ChunkPos> = forced
            .filter(|((kind, _), _)| *kind == TicketKind::Forced)
            .map(|(_, &(chunk, _))| chunk)
            .collect();
        out.sort_by_key(|c| (c.z, c.x.cast_unsigned()));
        out
    }

    pub(crate) fn is_forced(&self, chunk: ChunkPos) -> bool {
        self.all.contains_key(&key(chunk, TicketKind::Forced))
    }

    /// Whether a ticket counts down, so that the save goes stale by itself.
    pub(crate) fn times_out(&self) -> bool {
        self.all.values().any(|(kind, _)| kind.timeout().is_some())
    }

    /// Adds to the chunks that run scheduled ticks, and to those that also get random ticks.
    pub(crate) fn ticking(&self, block: &mut BTreeSet<ChunkPos>, random: &mut BTreeSet<ChunkPos>) {
        for (&(chunk, _), &(kind, _)) in &self.all {
            block.extend(square(chunk, kind.block_radius()));
            random.extend(square(chunk, kind.random_radius()));
        }
    }

    /// Whether no chunk is kept.
    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty()
    }
}

fn key(chunk: ChunkPos, kind: TicketKind) -> (ChunkPos, u8) {
    (chunk, kind.level())
}

fn square(center: ChunkPos, radius: u8) -> impl Iterator<Item = ChunkPos> {
    let side = move |c: i32| c.saturating_sub(radius.into())..=c.saturating_add(radius.into());
    side(center.z).flat_map(move |z| side(center.x).map(move |x| ChunkPos { x, z }))
}

impl WorldChunks {
    /// Holds a ticket. One that is held already starts its time again.
    pub(crate) fn keep(&mut self, ticket: Ticket) {
        let Ticket {
            kind,
            chunk,
            ticks_left,
        } = ticket;
        let new = self.kept.all.insert(key(chunk, kind), (kind, ticks_left));
        self.kept.changed();
        if new.is_none() {
            self.kept.moved = true;
            let shape = Shape::new(&self.pipeline, kind.loaded_radius().into());
            self.add_shape(chunk, &shape);
        }
    }

    /// Lets a ticket go; whether it was held.
    pub(crate) fn release(&mut self, chunk: ChunkPos, kind: TicketKind) -> bool {
        if self.kept.all.remove(&key(chunk, kind)).is_none() {
            return false;
        }
        self.kept.changed();
        self.kept.moved = true;
        let shape = Shape::new(&self.pipeline, kind.loaded_radius().into());
        self.remove_shape(chunk, &shape);
        true
    }

    /// Counts the chunks of every ticket again, after the chunks were dropped.
    pub(super) fn recount_tickets(&mut self) {
        for ticket in self.kept.tickets() {
            let shape = Shape::new(&self.pipeline, ticket.kind.loaded_radius().into());
            self.add_shape(ticket.chunk, &shape);
        }
    }

    /// Counts one tick off the tickets that time out, and lets go of those that have none left.
    pub(crate) fn expire_tickets(&mut self) {
        let mut over = Vec::new();
        for (&(chunk, _), (kind, left)) in &mut self.kept.all {
            if kind.timeout().is_some() {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    over.push((chunk, *kind));
                }
            }
        }
        for (chunk, kind) in over {
            self.release(chunk, kind);
        }
    }
}
