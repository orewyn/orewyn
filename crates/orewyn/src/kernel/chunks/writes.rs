//! Steps that write the chunks around their own: which may run, whether what one read still
//! holds, and where what it wrote goes.

use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Status, Step};

use super::jobs::{Action, Job};
use super::world::WorldChunks;

/// The chunks within `radius` of `pos`, in x then z order.
fn square(pos: ChunkPos, radius: i32) -> impl Iterator<Item = ChunkPos> {
    (-radius..=radius).flat_map(move |dx| {
        (-radius..=radius).map(move |dz| ChunkPos {
            x: pos.x.saturating_add(dx),
            z: pos.z.saturating_add(dz),
        })
    })
}

impl WorldChunks {
    /// Whether a chunk before `pos` in x then z order, whose writes overlap those of `pos`,
    /// still has to take `step`. Such chunks take it in that order, so the same request gives
    /// the same chunks, and two overlapping steps do not run at once.
    pub(super) fn earlier_writer_waits(&self, pos: ChunkPos, step: Step) -> bool {
        square(pos, 2 * i32::from(step.radius))
            .take_while(|other| *other < pos)
            .any(|other| {
                self.entries.get(&other).is_some_and(|e| {
                    let wanted = e.wants.status().is_some_and(|w| w >= step.status);
                    let below = e.chunk.as_ref().is_some_and(|c| c.status < step.status);
                    !e.failed && wanted && below
                })
            })
    }

    /// Whether the chunk is still the one that the step read, and for a writing step the
    /// chunks around it too.
    pub(super) fn is_current(&self, job: &Job) -> bool {
        let holds = |pos: ChunkPos, read: &Arc<Chunk>| {
            let chunk = self.entries.get(&pos).and_then(|e| e.chunk.as_ref());
            chunk.is_some_and(|c| Arc::ptr_eq(c, read))
        };
        let writes = matches!(job.action, Action::Step(s) if s.writes);
        holds(job.pos, &job.center)
            && (!writes
                || job.nbrs.iter().all(|(dx, dz, read)| {
                    let pos = ChunkPos {
                        x: job.pos.x + i32::from(*dx),
                        z: job.pos.z + i32::from(*dz),
                    };
                    holds(pos, read)
                }))
    }

    /// Puts the neighbours that a writing step changed in their place. A chunk at `full`
    /// never changes because of generation, so what a step wrote into one is dropped.
    pub(super) fn write_around(&mut self, written: Vec<Chunk>) {
        for mut chunk in written {
            let pos = chunk.pos;
            let Some(e) = self.entries.get_mut(&pos) else {
                continue;
            };
            let Some(before) = e.chunk.as_ref().filter(|c| c.status < Status::Full) else {
                continue;
            };
            chunk.status = before.status;
            e.chunk = Some(Arc::new(chunk));
            e.version += 1;
            // Light beside it may have been made, or be made now, from what was there.
            for near in square(pos, 1) {
                self.flights.light_changed(near);
                if self.full(near).is_some() && self.providers.lighting.is_some() {
                    self.relight.insert(near);
                }
            }
            self.changed(pos);
        }
    }
}
