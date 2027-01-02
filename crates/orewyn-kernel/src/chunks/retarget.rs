//! Moving tickets from the views that viewers leave to the ones that they take. A view that
//! moved a little shares most chunks with the one before, so only the chunks whose status differs
//! change their counts, and of the rest only those that still wait for a step are queued again.

use std::collections::BTreeSet;

use orewyn_shared::world::{ChunkPos, Status};

use super::entry::Entry;
use super::shape::Shape;
use super::tickets::{distance, nearest, queue, unmarked};
use super::world::WorldChunks;

/// A view: where its viewer stands, and what it needs.
pub(super) type View = (ChunkPos, Shape);

impl WorldChunks {
    /// Counts the views `added` and takes back the views `removed`, for viewers that only look
    /// ahead with `ahead`. Each added view is one request.
    pub(super) fn retarget(&mut self, added: &[View], removed: &[View], ahead: bool) {
        let pairs = pair(added, removed);
        // The new tickets first: a chunk that both views hold never looks unwanted.
        for (view, from) in added.iter().zip(&pairs) {
            let from = from.and_then(|i| removed.get(i));
            let takes = self.count_view(view, from, ahead);
            self.place_view(view, takes);
        }
        for (i, view) in removed.iter().enumerate() {
            let to = pairs.iter().position(|p| *p == Some(i));
            self.uncount_view(view, to.and_then(|i| added.get(i)), ahead);
        }
    }

    /// Counts the chunks of `shape` around `viewer` as wanted, and returns what has to be
    /// placed.
    pub(super) fn count_shape(
        &mut self,
        viewer: ChunkPos,
        shape: &Shape,
    ) -> Vec<(ChunkPos, Status)> {
        self.count_view(&(viewer, shape.clone()), None, false)
    }

    /// Takes back what [`Self::count_shape`] counted.
    pub(super) fn remove_shape(&mut self, viewer: ChunkPos, shape: &Shape) {
        self.uncount_view(&(viewer, shape.clone()), None, false);
    }

    /// Counts a view, without what it has in common with `from`, which is taken back after it.
    fn count_view(
        &mut self,
        (viewer, shape): &View,
        from: Option<&View>,
        ahead: bool,
    ) -> Vec<(ChunkPos, Status)> {
        let viewer = *viewer;
        // What both views hold alike keeps its count, but is nearer to a viewer or farther.
        if let Some((old, before)) = from {
            for pos in self.waiting_in(viewer, shape) {
                if before.status_at(*old, pos) == shape.status_at(viewer, pos)
                    && let Some(e) = self.entries.get_mut(&pos)
                {
                    let near = distance(viewer, pos).min(e.queued.map_or(u64::MAX, unmarked));
                    queue(&mut self.behind, pos, e, near);
                }
            }
        }
        let mut takes = Vec::new();
        for (pos, status) in differing((viewer, shape), from) {
            let Some(status) = status else {
                continue;
            };
            let e = self.entries.entry(pos).or_insert_with(|| {
                self.unloaded.push(pos);
                Entry::default()
            });
            if ahead {
                e.wants.change_ahead(status, true);
            } else {
                e.wants.change(status, true);
            }
            let near = distance(viewer, pos).min(e.queued.map_or(u64::MAX, unmarked));
            queue(&mut self.behind, pos, e, near);
            takes.push((pos, status));
        }
        takes
    }

    /// Takes back a view, without what it has in common with `to`, which was counted before.
    fn uncount_view(&mut self, (viewer, shape): &View, to: Option<&View>, ahead: bool) {
        let viewer = *viewer;
        // Wanted until the last tick, so it stays `unload-delay` ticks from there.
        let due = self.tick.saturating_add(self.settings.unload_delay);
        if let Some((new, after)) = to {
            for pos in self.waiting_in(viewer, shape) {
                if after.status_at(*new, pos) == shape.status_at(viewer, pos)
                    && let Some(e) = self.entries.get_mut(&pos)
                {
                    leave_queue_of(&mut self.behind, &self.viewers, viewer, pos, e);
                }
            }
        }
        let writing = self.writing().map(|step| step.status);
        for (pos, status) in differing((viewer, shape), to) {
            let Some(status) = status else {
                continue;
            };
            let Some(e) = self.entries.get_mut(&pos) else {
                continue;
            };
            if ahead {
                e.wants.change_ahead(status, false);
            } else {
                e.wants.change(status, false);
            }
            if e.wants.status().is_none() {
                e.leaves_at = due;
                self.leaving.insert((due, pos));
            }
            leave_queue_of(&mut self.behind, &self.viewers, viewer, pos, e);
            // As `displace`, without a second search for the entry.
            if e.wants.status() < writing {
                e.place = None;
            }
        }
    }

    /// The chunks of a view that are queued for a step. Goes through the queue or through the
    /// view, whichever is shorter.
    fn waiting_in(&self, viewer: ChunkPos, shape: &Shape) -> Vec<ChunkPos> {
        let side = usize::try_from(shape.radius()).unwrap_or(0) * 2 + 1;
        if self.behind.len() <= side.saturating_mul(side) {
            let queued = self.behind.iter().map(|(_, pos)| *pos);
            queued
                .filter(|pos| shape.status_at(viewer, *pos).is_some())
                .collect()
        } else {
            let queued = |pos: &ChunkPos| self.entries.get(pos).is_some_and(|e| e.queued.is_some());
            shape.chunks(viewer).filter(queued).collect()
        }
    }

    /// Places what a view newly wants at the writing step, as one request with the corner of the
    /// whole view.
    fn place_view(&mut self, (viewer, shape): &View, takes: Vec<(ChunkPos, Status)>) {
        let Some(step) = self.writing() else {
            return;
        };
        let reach = shape.reach(step.status).unwrap_or(0);
        let corner = ChunkPos {
            x: viewer.x.saturating_sub(reach),
            z: viewer.z.saturating_sub(reach),
        };
        let takes = takes.into_iter().filter(|(_, s)| *s >= step.status);
        self.place_from(corner, takes.map(|(pos, _)| pos).collect());
    }
}

/// Queues a chunk again after the view of `viewer` left it or moved over it.
fn leave_queue_of(
    behind: &mut BTreeSet<(u64, ChunkPos)>,
    viewers: &[ChunkPos],
    viewer: ChunkPos,
    pos: ChunkPos,
    e: &mut Entry,
) {
    if e.queued.map(unmarked) == Some(distance(viewer, pos)) || !e.is_behind() {
        // Only a chunk that stays queued needs the search through all viewers.
        let near = e.is_behind().then(|| nearest(viewers, pos));
        queue(behind, pos, e, near.unwrap_or_default());
    }
}

/// For each added view, the removed one that it moved from: the nearest that still overlaps it
/// by half. A view with none, as after a teleport, is counted whole.
fn pair(added: &[View], removed: &[View]) -> Vec<Option<usize>> {
    let mut free: Vec<bool> = vec![true; removed.len()];
    let pairs = added.iter().map(|(at, shape)| {
        let near = removed.iter().enumerate().filter_map(|(i, (from, old))| {
            let far = at.x.abs_diff(from.x).max(at.z.abs_diff(from.z));
            let half = shape.radius().min(old.radius()).unsigned_abs();
            (free.get(i) == Some(&true) && far <= half).then_some((far, i))
        });
        let (_, i) = near.min()?;
        *free.get_mut(i)? = false;
        Some(i)
    });
    pairs.collect()
}

/// The chunks of either view whose status in `view` is not the one in `other`, and all chunks of
/// `view` with no `other`, each with its status in `view`. Only the edges of the squares are
/// walked.
fn differing(
    (at, shape): (ChunkPos, &Shape),
    other: Option<&View>,
) -> Vec<(ChunkPos, Option<Status>)> {
    let status = |pos| (pos, shape.status_at(at, pos));
    let Some((from, old)) = other else {
        return shape.chunks(at).map(status).collect();
    };
    // Most statuses reach as far as the next one, and one pair of squares does for both.
    let mut edges = Status::ALL.map(|level| (shape.reach(level), old.reach(level)));
    edges.sort_unstable();
    let mut out = Vec::new();
    for (i, &(new, was)) in edges.iter().enumerate() {
        if i > 0 && edges.get(i - 1) == Some(&(new, was)) {
            continue;
        }
        let new = new.map(|r| (at, r));
        let was = was.map(|r| (*from, r));
        outside(new, was, &mut out);
        outside(was, new, &mut out);
    }
    out.sort_unstable();
    out.dedup();
    let changed = out.into_iter().filter_map(|pos| {
        let now = shape.status_at(at, pos);
        (now != old.status_at(*from, pos)).then_some((pos, now))
    });
    changed.collect()
}

/// Adds the chunks of the square `of` that are not in the square `not`, each a centre and a
/// radius.
fn outside(of: Option<(ChunkPos, i32)>, not: Option<(ChunkPos, i32)>, out: &mut Vec<ChunkPos>) {
    let Some((c, r)) = of else {
        return;
    };
    let span = |mid: i32, r: i32| (mid.saturating_sub(r), mid.saturating_add(r));
    let ((west, east), (north, south)) = (span(c.x, r), span(c.z, r));
    for x in west..=east {
        let shared = not.filter(|(n, r)| n.x.abs_diff(x) <= r.unsigned_abs());
        let column = |z| ChunkPos { x, z };
        match shared.map(|(n, r)| span(n.z, r)) {
            None => out.extend((north..=south).map(column)),
            Some((top, bottom)) => {
                out.extend((north..=south.min(top.saturating_sub(1))).map(column));
                out.extend((north.max(bottom.saturating_add(1))..=south).map(column));
            }
        }
    }
}
