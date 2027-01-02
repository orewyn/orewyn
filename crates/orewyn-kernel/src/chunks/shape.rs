//! What one viewer needs ([`Shape`]), and how many viewers want each chunk ([`Wants`]).

use orewyn_shared::world::{ChunkPos, Status};

use super::plan::{self, Pipeline};

/// The chunks that a viewer needs, and the status of each. A view is a square and each step
/// reads a square around a chunk, so the status of a chunk follows from its distance to the view
/// alone, counted in rings.
#[derive(Clone)]
pub(super) struct Shape {
    view: u32,
    /// The status by the distance past the view, which is never empty: `[0]` is the view.
    rings: Vec<Status>,
}

impl Shape {
    pub fn new(pipeline: &Pipeline, view_distance: u32) -> Self {
        let mut rings = Vec::new();
        // What one chunk needs, which is what the edge of any view needs.
        for (pos, status) in plan::required(pipeline, [ChunkPos { x: 0, z: 0 }]) {
            let at = pos.x.unsigned_abs().max(pos.z.unsigned_abs()) as usize;
            rings.resize(rings.len().max(at + 1), status);
            if let Some(ring) = rings.get_mut(at) {
                *ring = status;
            }
        }
        Self {
            view: view_distance.min(i32::MAX.unsigned_abs() / 4),
            rings,
        }
    }

    /// The status that a viewer at `viewer` needs of the chunk `pos`, if it needs it at all.
    pub fn status_at(&self, viewer: ChunkPos, pos: ChunkPos) -> Option<Status> {
        let at = viewer.x.abs_diff(pos.x).max(viewer.z.abs_diff(pos.z));
        self.rings
            .get(at.saturating_sub(self.view) as usize)
            .copied()
    }

    /// The distance to which chunks are needed at `status` or above.
    pub fn reach(&self, status: Status) -> Option<i32> {
        let ring = self.rings.iter().rposition(|s| *s >= status)?;
        i32::try_from(self.view as usize + ring).ok()
    }

    /// The distance to which chunks are needed at all.
    pub fn radius(&self) -> i32 {
        let rings = self.rings.len().saturating_sub(1);
        i32::try_from(self.view as usize + rings).unwrap_or(i32::MAX / 2)
    }

    /// The chunks that a viewer at `viewer` needs.
    pub fn chunks(&self, viewer: ChunkPos) -> impl Iterator<Item = ChunkPos> {
        super::writes::square(viewer, self.radius())
    }

    /// This shape with no chunk wanted above `status`.
    pub fn capped(&self, status: Status) -> Self {
        Self {
            view: self.view,
            rings: self.rings.iter().map(|s| (*s).min(status)).collect(),
        }
    }
}

/// How many viewers want a chunk, by the status that they want it at, and how many of those
/// only look ahead at it.
#[derive(Default, Clone, PartialEq, Eq, Debug)]
pub(super) struct Wants {
    all: [u16; Status::ALL.len()],
    ahead: [u16; Status::ALL.len()],
}

impl Wants {
    /// The highest status that is wanted, `None` with no viewer.
    pub fn status(&self) -> Option<Status> {
        let at = self.all.iter().rposition(|n| *n > 0)?;
        Status::ALL.get(at).copied()
    }

    /// [`Self::status`] without the look ahead.
    pub fn now(&self) -> Option<Status> {
        let mut counts = self.all.iter().zip(&self.ahead);
        let at = counts.rposition(|(all, ahead)| all > ahead)?;
        Status::ALL.get(at).copied()
    }

    /// Viewers are distinct chunks within view distance of this one: at most 65 by 65 plus the
    /// rings of the plan, and as many again that look ahead. A kind of ticket adds at most one
    /// for each chunk within its far smaller radius. So the count cannot reach the limit of
    /// the type.
    pub fn change(&mut self, status: Status, up: bool) {
        count(&mut self.all, status, up);
    }

    /// [`Self::change`] for a viewer that looks ahead.
    pub fn change_ahead(&mut self, status: Status, up: bool) {
        count(&mut self.all, status, up);
        count(&mut self.ahead, status, up);
    }
}

fn count(counts: &mut [u16; Status::ALL.len()], status: Status, up: bool) {
    if let Some(n) = counts.get_mut(usize::from(status as u8)) {
        *n = if up {
            n.saturating_add(1)
        } else {
            n.saturating_sub(1)
        };
    }
}
