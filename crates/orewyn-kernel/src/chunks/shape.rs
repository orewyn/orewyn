//! What one viewer needs ([`Shape`]), and how many viewers want each chunk ([`Wants`]).

use orewyn_shared::world::{ChunkPos, Status};

use super::plan::{self, Pipeline};

/// The chunks that a viewer at `(0, 0)` needs, and the status of each, in position order.
pub(super) struct Shape(Vec<(ChunkPos, Status)>);

impl Shape {
    /// Each chunk by its offset from the viewer, with the status that it needs.
    pub fn chunks(&self) -> &[(ChunkPos, Status)] {
        &self.0
    }

    pub fn new(pipeline: &Pipeline, view_distance: u32) -> Self {
        let view = i32::try_from(view_distance).unwrap_or(i32::MAX / 4);
        let square = (-view..=view).flat_map(|z| (-view..=view).map(move |x| ChunkPos { x, z }));
        Self(plan::required(pipeline, square).into_iter().collect())
    }

    /// This shape with no chunk wanted above `status`.
    pub fn capped(&self, status: Status) -> Self {
        Self(self.0.iter().map(|(p, s)| (*p, (*s).min(status))).collect())
    }
}

/// How many viewers want a chunk, by the status that they want it at, and how many of those
/// only look ahead at it.
#[derive(Default)]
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
