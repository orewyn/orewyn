//! Tickets: which chunks the viewers of a world want, and to which status.
//!
//! What one viewer needs has the same shape wherever the viewer stands, so the shape is worked
//! out once ([`Shape`]). Each chunk counts the viewers that want it at each status, and only a
//! viewer that enters or leaves a chunk column changes counts. A tick in which nobody crosses a
//! chunk border costs nothing here ([ADR-0118](../../../../docs/adr/ADR-0118-ticks-cost-what-changed.md)).

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::{ChunkPos, Status};

use super::entry::Entry;
use super::plan::{self, Pipeline};
use super::world::WorldChunks;

/// The chunks that a viewer at `(0, 0)` needs, and the status of each, in position order.
pub(super) struct Shape(Vec<(ChunkPos, Status)>);

impl Shape {
    pub fn new(pipeline: &Pipeline, view_distance: u32) -> Self {
        let view = i32::try_from(view_distance).unwrap_or(i32::MAX / 4);
        let square = (-view..=view).flat_map(|z| (-view..=view).map(move |x| ChunkPos { x, z }));
        Self(plan::required(pipeline, square).into_iter().collect())
    }
}

/// How many viewers want a chunk, by the status that they want it at.
#[derive(Default)]
pub(super) struct Wants([u16; Status::ALL.len()]);

impl Wants {
    /// The highest status that a viewer wants, `None` with no viewer.
    pub fn status(&self) -> Option<Status> {
        let at = self.0.iter().rposition(|n| *n > 0)?;
        Status::ALL.get(at).copied()
    }

    /// Viewers are distinct chunks within view distance of this one: at most 65 by 65 plus the
    /// rings of the plan. A kind of ticket adds at most one for each chunk within its far
    /// smaller radius. So the count cannot reach the limit of the type.
    fn change(&mut self, status: Status, up: bool) {
        if let Some(n) = self.0.get_mut(usize::from(status as u8)) {
            *n = if up {
                n.saturating_add(1)
            } else {
                n.saturating_sub(1)
            };
        }
    }
}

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
        for v in before {
            if self.viewers.binary_search(&v).is_err() {
                self.remove_viewer(v);
            }
        }
    }

    /// The chunks around a player that it holds tickets for.
    #[must_use]
    pub fn view_distance(&self) -> u32 {
        self.settings.view_distance
    }

    /// Moves the tickets of every viewer to a new view distance.
    pub(crate) fn set_view_distance(&mut self, view_distance: u32) {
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
        for (offset, status) in &shape.0 {
            let pos = at(viewer, *offset);
            let e = self.entries.entry(pos).or_insert_with(|| {
                self.unloaded.push(pos);
                Entry::default()
            });
            e.wants.change(*status, true);
            let near = distance(viewer, pos).min(e.queued.unwrap_or(u64::MAX));
            queue(&mut self.behind, pos, e, near);
        }
        let needed = shape.0.iter();
        needed
            .map(|(offset, status)| (at(viewer, *offset), *status))
            .collect()
    }

    /// Takes back what [`Self::add_shape`] counted.
    pub(super) fn remove_shape(&mut self, viewer: ChunkPos, shape: &Shape) {
        // Wanted until the last tick, so it stays `unload-delay` ticks from there.
        let due = self.tick.saturating_add(self.settings.unload_delay);
        for (offset, status) in &shape.0 {
            let pos = at(viewer, *offset);
            let Some(e) = self.entries.get_mut(&pos) else {
                continue;
            };
            e.wants.change(*status, false);
            if e.queued == Some(distance(viewer, pos)) || !e.is_behind() {
                queue(&mut self.behind, pos, e, nearest(&self.viewers, pos));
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
            let near = e.queued.unwrap_or_else(|| nearest(&self.viewers, pos));
            queue(&mut self.behind, pos, e, near);
        }
    }
}

/// Keeps `behind`, the queue of the chunks with steps to take, in line with an entry: in it at
/// the distance `near` while the chunk is below what is wanted, and out of it after that.
fn queue(behind: &mut BTreeSet<(u64, ChunkPos)>, pos: ChunkPos, e: &mut Entry, near: u64) {
    let place = e.is_behind().then_some(near);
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
