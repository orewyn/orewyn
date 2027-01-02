//! The terrain ahead of a moving player. A player who crossed a chunk border is expected to
//! cross the next one the same way, so the chunks of the view there are wanted now, but only as
//! far as generation takes a chunk before it is finished and lit
//! ([ADR-3713](../../../../docs/adr/ADR-3713-chunks-ahead-of-moving-players-are-margins.md)).
//! So no chunk reaches `full`, and with it a client or a plugin, before a viewer wants it.
//! Their steps come after every other step, and never fill more threads than stand idle.

use std::collections::BTreeSet;

use orewyn_shared::world::{ChunkPos, Status};

use super::shape::Shape;
use super::world::WorldChunks;

/// Added to the distance of a chunk in the queue of steps while only the look ahead wants its
/// next step, so that it comes after every step that a viewer or a ticket waits for.
pub(super) const AFTER: u64 = 1 << 48;

/// Past the places of the look ahead. Those from here on are of no distance, as the ones of
/// pregeneration, and never carry the mark.
pub(super) const PAST: u64 = 2 * AFTER;

/// The ticks for which the look ahead lasts after a crossing: 10 s. A player who stands
/// longer gets none.
pub(super) const KEEP: u64 = 200;

/// A viewer who crossed a border, and where it is expected next. At most one for each viewer,
/// so the work ahead is bounded by two rows of chunks around a view for each.
#[derive(Clone, Copy)]
pub(super) struct Moving {
    at: ChunkPos,
    to: ChunkPos,
    radius: u32,
    until: u64,
}

/// Where `to` is expected after `from`: one more step the same way. `None` unless the two are
/// next to each other, so a teleport expects nothing.
fn next(from: ChunkPos, to: ChunkPos) -> Option<ChunkPos> {
    let (dx, dz) = (to.x.checked_sub(from.x)?, to.z.checked_sub(from.z)?);
    (dx.unsigned_abs().max(dz.unsigned_abs()) == 1).then(|| {
        Some(ChunkPos {
            x: to.x.checked_add(dx)?,
            z: to.z.checked_add(dz)?,
        })
    })?
}

impl WorldChunks {
    /// Looks ahead of the viewers that moved since `before`. The others keep what they had.
    pub(super) fn look_ahead(&mut self, before: &[ChunkPos]) {
        // Without threads beside the ticks the steps would run in the tick.
        if !self.settings.beside_ticks || self.pipeline.generated() == Status::Empty {
            return;
        }
        let left: Vec<ChunkPos> = (before.iter().copied())
            .filter(|p| self.viewers.binary_search(p).is_err())
            .collect();
        let mut moving = Vec::new();
        for &at in &self.viewers {
            if before.binary_search(&at).is_ok() {
                let radius = self.radius_at(at);
                let had = self.ahead.iter().find(|m| m.at == at);
                moving.extend(had.map(|&m| Moving { radius, ..m }));
            } else if let Some(to) = left.iter().find_map(|&from| next(from, at)) {
                let until = self.tick.saturating_add(KEEP);
                let radius = self.radius_at(at);
                moving.push(Moving {
                    at,
                    to,
                    radius,
                    until,
                });
            }
        }
        self.want_ahead(moving);
    }

    /// Drops the look ahead of the viewers that stood too long.
    pub(super) fn stop_looking(&mut self) {
        if self.ahead.iter().any(|m| m.until <= self.tick) {
            let moving = (self.ahead.iter().copied())
                .filter(|m| m.until > self.tick)
                .collect();
            self.want_ahead(moving);
        }
    }

    fn want_ahead(&mut self, moving: Vec<Moving>) {
        let targets = |m: &[Moving]| {
            let all = m.iter().map(|m| (m.to, m.radius));
            all.collect::<BTreeSet<(ChunkPos, u32)>>()
        };
        let (had, now) = (targets(&self.ahead), targets(&moving));
        self.ahead = moving;
        if had == now {
            return;
        }
        let mut shapes = |targets: Vec<&(ChunkPos, u32)>| {
            let shapes = targets.into_iter();
            shapes
                .map(|&(to, radius)| (to, self.capped_shape(radius)))
                .collect::<Vec<_>>()
        };
        let added = shapes(now.difference(&had).collect());
        let removed = shapes(had.difference(&now).collect());
        self.retarget(&added, &removed, true);
    }

    fn capped_shape(&mut self, radius: u32) -> Shape {
        let shape = self.shape_of(radius);
        shape.capped(self.pipeline.generated())
    }

    /// Where each viewer that looks ahead is expected, and its view distance.
    #[cfg(test)]
    pub(super) fn targets(&self) -> BTreeSet<(ChunkPos, u32)> {
        self.ahead.iter().map(|m| (m.to, m.radius)).collect()
    }

    /// Takes back every look ahead, as before a change of the view distance.
    pub(super) fn forget_ahead(&mut self) {
        self.want_ahead(Vec::new());
    }
}
