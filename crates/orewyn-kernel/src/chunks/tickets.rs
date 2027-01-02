//! Tickets: which chunks the viewers of a world want, and to which status.
//!
//! What one viewer needs has the same shape wherever the viewer stands, so the shape is worked
//! out once ([`Shape`]). Each chunk counts the viewers that want it at each status, and only a
//! viewer that enters or leaves a chunk column changes counts. A tick in which nobody crosses a
//! chunk border costs nothing here ([ADR-0118](../../../../docs/adr/ADR-0118-ticks-cost-what-changed.md)).

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::{ChunkPos, Status};

use super::ahead::{AFTER, PAST};
use super::entry::Entry;
use super::plan;
use super::shape::Shape;
use super::world::WorldChunks;

impl WorldChunks {
    /// Moves the tickets to these viewers.
    pub(super) fn set_viewers(&mut self, viewers: &[ChunkPos]) {
        let mut now = viewers.to_vec();
        now.sort_unstable();
        now.dedup();
        if now == self.viewers {
            return;
        }
        let before = std::mem::replace(&mut self.viewers, now);
        // The new tickets first: a chunk that both views hold never looks unwanted.
        for i in 0..self.viewers.len() {
            if let Some(v) = self.viewers.get(i).copied()
                && before.binary_search(&v).is_err()
            {
                self.add_viewer(v);
            }
        }
        for &v in &before {
            if self.viewers.binary_search(&v).is_err() {
                self.remove_viewer(v);
            }
        }
        // Last: what a viewer wants now is placed before what is only looked ahead at.
        self.look_ahead(&before);
    }

    /// The chunks around a player that it holds tickets for.
    #[must_use]
    pub fn view_distance(&self) -> u32 {
        self.settings.view_distance
    }

    /// Moves the tickets of every viewer to a new view distance.
    pub(crate) fn set_view_distance(&mut self, view_distance: u32) {
        self.forget_ahead();
        self.settings.view_distance = view_distance;
        self.view_changed = true;
        let before = Arc::clone(&self.shape);
        self.shape = Arc::new(Shape::new(&self.pipeline, view_distance));
        let after = Arc::clone(&self.shape);
        // The new tickets first: a chunk that both views hold never looks unwanted.
        for viewer in self.viewers.clone() {
            self.add_shape(viewer, &after);
            self.remove_shape(viewer, &before);
        }
    }

    fn add_viewer(&mut self, viewer: ChunkPos) {
        let shape = Arc::clone(&self.shape);
        self.add_shape(viewer, &shape);
    }

    fn remove_viewer(&mut self, viewer: ChunkPos) {
        let shape = Arc::clone(&self.shape);
        self.remove_shape(viewer, &shape);
    }

    /// Counts the chunks of `shape` around `viewer` as wanted, as one request.
    pub(super) fn add_shape(&mut self, viewer: ChunkPos, shape: &Shape) {
        let needed = self.count_shape(viewer, shape);
        self.place(needed);
    }

    /// [`Self::add_shape`] without the request: returns what has to be placed.
    pub(super) fn count_shape(
        &mut self,
        viewer: ChunkPos,
        shape: &Shape,
    ) -> Vec<(ChunkPos, Status)> {
        self.count(viewer, shape, false)
    }

    /// [`Self::count_shape`], for a viewer that only looks ahead with `ahead`.
    pub(super) fn count(
        &mut self,
        viewer: ChunkPos,
        shape: &Shape,
        ahead: bool,
    ) -> Vec<(ChunkPos, Status)> {
        for (offset, status) in shape.chunks() {
            let pos = at(viewer, *offset);
            let e = self.entries.entry(pos).or_insert_with(|| {
                self.unloaded.push(pos);
                Entry::default()
            });
            if ahead {
                e.wants.change_ahead(*status, true);
            } else {
                e.wants.change(*status, true);
            }
            let near = distance(viewer, pos).min(e.queued.map_or(u64::MAX, unmarked));
            queue(&mut self.behind, pos, e, near);
        }
        let needed = shape.chunks().iter();
        needed
            .map(|(offset, status)| (at(viewer, *offset), *status))
            .collect()
    }

    /// Takes back what [`Self::add_shape`] counted.
    pub(super) fn remove_shape(&mut self, viewer: ChunkPos, shape: &Shape) {
        self.uncount(viewer, shape, false);
    }

    /// [`Self::remove_shape`], for what [`Self::count`] counted.
    pub(super) fn uncount(&mut self, viewer: ChunkPos, shape: &Shape, ahead: bool) {
        // Wanted until the last tick, so it stays `unload-delay` ticks from there.
        let due = self.tick.saturating_add(self.settings.unload_delay);
        for (offset, status) in shape.chunks() {
            let pos = at(viewer, *offset);
            let Some(e) = self.entries.get_mut(&pos) else {
                continue;
            };
            if ahead {
                e.wants.change_ahead(*status, false);
            } else {
                e.wants.change(*status, false);
            }
            if e.queued.map(unmarked) == Some(distance(viewer, pos)) || !e.is_behind() {
                // Only a chunk that stays queued needs the search through all viewers.
                let near = e.is_behind().then(|| nearest(&self.viewers, pos));
                queue(&mut self.behind, pos, e, near.unwrap_or_default());
            }
            if e.wants.status().is_none() {
                e.leaves_at = due;
                self.leaving.insert((due, pos));
            }
            self.displace(pos);
        }
    }

    /// Wants one chunk at `full` with no viewer, until [`Self::unpin`].
    pub(super) fn pin(&mut self, chunk: ChunkPos) {
        self.pin_at(chunk, None);
        self.place_around(&[chunk]);
    }

    /// [`Self::pin`], with the chunks that no viewer is near queued at `near` in place of
    /// their distance to the nearest viewer.
    pub(super) fn pin_at(&mut self, chunk: ChunkPos, near: Option<u64>) {
        for (pos, status) in plan::required(&self.pipeline, [chunk]) {
            let e = self.entries.entry(pos).or_insert_with(|| {
                self.unloaded.push(pos);
                Entry::default()
            });
            e.wants.change(status, true);
            let at = near.unwrap_or_else(|| nearest(&self.viewers, pos));
            let at = e.queued.unwrap_or(at);
            queue(&mut self.behind, pos, e, at);
        }
    }

    pub(super) fn unpin(&mut self, chunk: ChunkPos) {
        self.unpin_after(chunk, self.settings.unload_delay);
    }

    /// Takes back a pin, and lets a chunk that nothing else wants leave after `delay` ticks.
    pub(super) fn unpin_after(&mut self, chunk: ChunkPos, delay: u64) {
        let due = self.tick.saturating_add(delay);
        for (pos, status) in plan::required(&self.pipeline, [chunk]) {
            let Some(e) = self.entries.get_mut(&pos) else {
                continue;
            };
            e.wants.change(status, false);
            if !e.is_behind() {
                queue(&mut self.behind, pos, e, 0);
            }
            if e.wants.status().is_none() {
                e.leaves_at = due;
                self.leaving.insert((due, pos));
            }
            self.displace(pos);
        }
    }

    /// Puts a chunk that changed in the queue of the chunks with steps to take, or takes it out.
    pub(super) fn requeue(&mut self, pos: ChunkPos) {
        if let Some(e) = self.entries.get_mut(&pos) {
            let near = e.queued.map(unmarked);
            let near = near.unwrap_or_else(|| nearest(&self.viewers, pos));
            queue(&mut self.behind, pos, e, near);
        }
    }
}

/// Keeps `behind`, the queue of the chunks with steps to take, in line with an entry: in it at
/// the distance `near` while the chunk is below what is wanted, and out of it after that.
fn queue(behind: &mut BTreeSet<(u64, ChunkPos)>, pos: ChunkPos, e: &mut Entry, near: u64) {
    // Marked once its next step is one that only the look ahead wants.
    let status = e.chunk.as_ref().map_or(Status::Empty, |c| c.status);
    let now = e.wants.now().is_some_and(|now| status < now);
    let near = unmarked(near);
    let mark = if now || near >= PAST { 0 } else { AFTER };
    let place = e.is_behind().then(|| near + mark);
    if place == e.queued {
        return;
    }
    if let Some(old) = e.queued {
        behind.remove(&(old, pos));
    }
    if let Some(new) = place {
        behind.insert((new, pos));
    }
    e.queued = place;
}

/// A place in the queue without the mark of the look ahead.
fn unmarked(place: u64) -> u64 {
    if place < PAST { place % AFTER } else { place }
}

/// The square of the distance between two chunks.
fn distance(a: ChunkPos, b: ChunkPos) -> u64 {
    let (dx, dz) = (u64::from(a.x.abs_diff(b.x)), u64::from(a.z.abs_diff(b.z)));
    (dx * dx).saturating_add(dz * dz)
}

/// The square of the distance to the nearest viewer.
fn nearest(viewers: &[ChunkPos], pos: ChunkPos) -> u64 {
    viewers.iter().map(|v| distance(*v, pos)).min().unwrap_or(0)
}

fn at(viewer: ChunkPos, offset: ChunkPos) -> ChunkPos {
    ChunkPos {
        x: viewer.x.saturating_add(offset.x),
        z: viewer.z.saturating_add(offset.z),
    }
}
