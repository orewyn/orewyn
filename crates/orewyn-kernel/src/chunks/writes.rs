//! What a step made: whether what it read still holds, where it goes, and which light it makes
//! old. Which writing step runs when is in [`tiles`](super::tiles).

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{Chunk, ChunkPos, Status};

use super::jobs::{Action, Job};
use super::world::WorldChunks;
use crate::model::lighting::Lighting;

/// The blocks of a chunk section, in y, z, x order.
const SECTION: usize = 4096;

/// The chunks within `radius` of `pos`, in x then z order.
pub(super) fn square(pos: ChunkPos, radius: i32) -> impl Iterator<Item = ChunkPos> {
    (-radius..=radius).flat_map(move |dx| {
        (-radius..=radius).map(move |dz| ChunkPos {
            x: pos.x.saturating_add(dx),
            z: pos.z.saturating_add(dz),
        })
    })
}

impl WorldChunks {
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

    /// Puts what a writing step made in its place: `centres` have taken `status`, and the other
    /// chunks keep theirs. A chunk at `full` never changes because of generation, so what a step
    /// wrote into one is dropped.
    pub(super) fn write_tile(&mut self, centres: &[ChunkPos], status: Status, made: Vec<Chunk>) {
        for mut chunk in made {
            let pos = chunk.pos;
            let centre = centres.contains(&pos);
            let before = self.entries.get(&pos).and_then(|e| e.chunk.as_ref());
            let Some(before) = before.filter(|c| c.status < Status::Full) else {
                continue;
            };
            chunk.status = if centre { status } else { before.status };
            // Light beside it may have been made, or be made now, from what was there.
            let lighting = self.providers.lighting.as_deref().filter(|_| !centre);
            let beside = lighting.map(|l| lit_beside(l, before, &chunk));
            self.put(pos, Arc::new(chunk));
            if let Some(e) = self.entries.get_mut(&pos) {
                e.decorated = true;
            }
            if centre {
                self.step_done(pos);
            }
            self.light_again(beside.into_iter().flatten());
            self.changed(pos);
        }
    }

    /// Puts a chunk that a step made in its place.
    pub(super) fn put(&mut self, pos: ChunkPos, chunk: Arc<Chunk>) {
        let chunk = self.with_heights(chunk);
        if let Some(e) = self.entries.get_mut(&pos) {
            e.chunk = Some(chunk);
            e.ticking = None;
            e.version += 1;
        }
    }

    /// Whether no sky light falls straight down into the cell at `pos`: the dimension has none,
    /// or a block above takes from it. Read from the blocks, so it holds also where the stored
    /// light waits to be made again.
    pub(super) fn shaded(&self, lighting: &dyn Lighting, [x, y, z]: Pos) -> bool {
        let dimension = self.settings.dimension;
        let top = dimension.min_y.saturating_add(dimension.height);
        !dimension.sky_light
            || self.full(ChunkPos::of_block(x, z)).is_some_and(|chunk| {
                (y.saturating_add(1)..top).any(|y| {
                    chunk
                        .block(x, y, z)
                        .is_some_and(|s| lighting.dampening(s) > 0)
                })
            })
    }

    /// Lights these chunks again: the ones that are lit, and the ones that are being lit now.
    pub(super) fn light_again(&mut self, chunks: impl Iterator<Item = ChunkPos>) {
        for near in chunks {
            self.flights.light_changed(near);
            if self.full(near).is_some() && self.providers.lighting.is_some() {
                self.relight.insert(near);
            }
        }
    }
}

/// The chunks around `after` that light from a block reaches which a step changed. They may
/// have been lit before that step ran.
pub(super) fn lit_beside(
    lighting: &dyn Lighting,
    before: &Chunk,
    after: &Chunk,
) -> BTreeSet<ChunkPos> {
    let mut out = BTreeSet::new();
    let sections = before.sections.iter().zip(&after.sections);
    for (old, new) in sections.filter(|(old, new)| old.blocks != new.blocks) {
        for at in 0..SECTION {
            let (was, is) = (old.blocks.get(at), new.blocks.get(at));
            if was != is && lighting.changes_light(was, is) {
                let (x, z) = (at % 16, at / 16 % 16);
                out.extend(square(after.pos, 1).filter(|to| {
                    let near = |d: i32, at: usize| match d {
                        0 => true,
                        1 => at > 0,
                        _ => at < 15,
                    };
                    near(to.x - after.pos.x, x) && near(to.z - after.pos.z, z)
                }));
            }
        }
    }
    out.remove(&after.pos);
    out
}
