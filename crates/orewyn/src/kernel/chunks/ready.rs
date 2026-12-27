//! Which step a chunk can take now, and the chunks that the step reads.

use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Status, StatusPlan, Step};

use super::jobs::{Action, Job};
use super::tiles::Tile;
use super::world::WorldChunks;

impl WorldChunks {
    fn action(&self, status: Status) -> Action {
        let plan = self.pipeline.plan.as_ref();
        let step = plan.and_then(|p| {
            let below = p.steps().iter().filter(|s| s.status < Status::Full);
            below.copied().find(|s| s.status > status)
        });
        let finishing = plan.and_then(StatusPlan::finishing);
        match step {
            Some(s) => Action::Step(s),
            None if self.pipeline.lighting => Action::Light(finishing),
            None => Action::Finish(finishing),
        }
    }

    /// How far a job reads around its chunk, and the status that those chunks must have.
    fn reads(&self, action: Action) -> (u8, Status) {
        let shared = self.pipeline.generated();
        let last = |s: Option<Step>| s.map_or((0, Status::Empty), |s| (s.radius, s.needs));
        match action {
            Action::Step(s) => (s.radius, s.needs),
            Action::Light(s) => (last(s).0.max(1), shared),
            Action::Finish(s) if self.pipeline.writes() => (last(s).0.max(1), shared),
            Action::Finish(s) => last(s),
        }
    }

    /// The chunks around `pos`, if all are there at `needs` or higher.
    pub(super) fn neighbours(
        &self,
        pos: ChunkPos,
        radius: u8,
        needs: Status,
    ) -> Option<Vec<(i8, i8, Arc<Chunk>)>> {
        let mut out = Vec::new();
        if needs == Status::Empty {
            return Some(out);
        }
        let r = i8::try_from(radius).ok()?;
        for dz in -r..=r {
            for dx in -r..=r {
                if (dx, dz) == (0, 0) {
                    continue;
                }
                let q = ChunkPos {
                    x: pos.x + i32::from(dx),
                    z: pos.z + i32::from(dz),
                };
                let c = self.entries.get(&q)?.chunk.as_ref()?;
                if c.status < needs {
                    return None;
                }
                out.push((dx, dz, Arc::clone(c)));
            }
        }
        Some(out)
    }

    /// The step that the chunk at `pos` can take now, if its neighbours are there.
    pub(super) fn job(&self, pos: ChunkPos) -> Option<Job> {
        if self.waits(pos) {
            return None;
        }
        let center = self.entries.get(&pos)?.chunk.as_ref()?;
        let action = self.action(center.status);
        let (radius, needs) = self.reads(action);
        let tile = match action {
            Action::Step(step) if step.writes => self.tile(pos, step)?,
            _ => Tile {
                centres: Vec::new(),
                nbrs: self.neighbours(pos, radius, needs)?,
            },
        };
        Some(Job::new(action, pos, Arc::clone(center), tile))
    }
}
