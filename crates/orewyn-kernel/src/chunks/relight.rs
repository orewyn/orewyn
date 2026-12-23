//! Light after block changes: the chunks that a change can light or darken are lit again from
//! their 3 by 3 neighbours, as pool jobs
//! ([ADR 0196](../../../../docs/adr/0196-light-updates-relight-chunks.md)).
//!
//! `ponytail:` whole chunks. Upgrade path: vanilla's increase and decrease queues on the light
//! of the loaded chunks. A chunk that is saved or unloaded while it waits keeps its old light.

use std::sync::Arc;

use orewyn_world::behaviour::Pos;
use orewyn_world::provider::NeighbourRef;
use orewyn_world::{Chunk, ChunkLight, ChunkPos, SectionLight};

use super::world::WorldChunks;
use crate::tick::pool::Pool;

/// The most chunks that one tick lights again: the reach of one change. A constant, so the
/// result does not depend on the worker count.
const PER_TICK: usize = 9;

/// The farthest that a light level travels sideways.
const REACH: i32 = 15;

/// A chunk whose light changed, and which light sections did, one bit each from the lowest.
pub(crate) struct Relit {
    pub pos: ChunkPos,
    pub sky: u64,
    pub block: u64,
}

struct Job {
    pos: ChunkPos,
    chunk: Arc<Chunk>,
    nbrs: Vec<(i8, i8, Arc<Chunk>)>,
    light: Option<Result<ChunkLight, String>>,
}

fn changed(old: &[SectionLight], new: &[SectionLight]) -> u64 {
    new.iter()
        .enumerate()
        .take(64)
        .filter(|(i, s)| old.get(*i) != Some(*s))
        .fold(0, |mask, (i, _)| mask | 1 << i)
}

impl WorldChunks {
    /// Notes that the block at `pos` changed from `old` to `new`.
    pub(super) fn mark_relight(&mut self, [x, _, z]: Pos, old: u32, new: u32) {
        let Some(lighting) = &self.providers.lighting else {
            return;
        };
        if !lighting.changes_light(old, new) {
            return;
        }
        // REACH is less than a chunk, so these offsets name every chunk within it.
        for dz in [-REACH, 0, REACH] {
            for dx in [-REACH, 0, REACH] {
                let at = ChunkPos::of_block(x.saturating_add(dx), z.saturating_add(dz));
                self.relight.insert(at);
            }
        }
    }

    /// Lights some of the waiting chunks again and returns those that changed.
    pub(crate) fn relight(&mut self, pool: &Pool) -> Vec<Relit> {
        let mut jobs = Vec::new();
        while jobs.len() < PER_TICK {
            let Some(pos) = self.relight.pop_first() else {
                break;
            };
            // A chunk that is not full is lit later, with the new blocks.
            let needs = self.pipeline.generated();
            if let (Some(chunk), Some(nbrs)) = (self.full(pos), self.neighbours(pos, 1, needs)) {
                jobs.push(Job {
                    pos,
                    chunk,
                    nbrs,
                    light: None,
                });
            }
        }
        let Some(lighting) = self.providers.lighting.clone() else {
            return Vec::new();
        };
        pool.map(&mut jobs, |job| {
            let refs: Vec<NeighbourRef<'_>> = job
                .nbrs
                .iter()
                .map(|(dx, dz, c)| NeighbourRef {
                    dx: *dx,
                    dz: *dz,
                    chunk: c,
                })
                .collect();
            job.light = Some(lighting.light(&self.ctx, &job.chunk, &refs));
        });
        jobs.into_iter().filter_map(|job| self.lit(job)).collect()
    }

    fn lit(&mut self, job: Job) -> Option<Relit> {
        let light = match job.light? {
            Ok(light) => light,
            Err(why) => {
                tracing::error!(chunk = ?job.pos, "a chunk was not lit again: {why}");
                return None;
            }
        };
        let sky = changed(&job.chunk.light.sky, &light.sky);
        let block = changed(&job.chunk.light.block, &light.block);
        drop(job.chunk);
        if sky == 0 && block == 0 {
            return None;
        }
        let entry = self.entries.get_mut(&job.pos)?;
        Arc::make_mut(entry.chunk.as_mut()?).light = light;
        entry.version += 1;
        entry.written = true;
        Some(Relit {
            pos: job.pos,
            sky,
            block,
        })
    }
}
