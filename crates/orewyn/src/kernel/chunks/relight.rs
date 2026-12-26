//! Light after block changes. The provider updates the light of the chunks around the changes
//! ([ADR-0215](../../../../docs/adr/ADR-0215-block-changes-update-light-with-queues.md)). Where it
//! cannot, at the edge of the loaded chunks and where one tick changes very much of a chunk, the
//! chunks are lit again as a whole from their 3 by 3 neighbours, as pool jobs.
//!
//! `ponytail:` a chunk that is saved or unloaded while it waits to be lit as a whole keeps its
//! old light.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, LightSection, SectionLight};

use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;

/// The most chunks that one tick lights as a whole. A constant, so the result does not depend
/// on the worker count.
const PER_TICK: usize = 9;

/// The most changes of one chunk in one tick that are updated one by one: above this, lighting
/// the chunk as a whole costs less and is spread over ticks.
const MOST_UPDATES: usize = 512;

/// The farthest that a light level travels sideways.
const REACH: i32 = 15;

/// A chunk whose light changed, and which light sections did, one bit each from the lowest.
pub(crate) struct Relit {
    pub pos: ChunkPos,
    pub sky: u64,
    pub block: u64,
}

/// The sky and block masks of the chunks whose light changed.
type Masks = BTreeMap<ChunkPos, (u64, u64)>;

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

fn chunk_of([x, _, z]: Pos) -> ChunkPos {
    ChunkPos::of_block(x, z)
}

/// The chunks that light from a change can reach: [`REACH`] is less than a chunk.
fn reached([x, _, z]: Pos) -> impl Iterator<Item = ChunkPos> {
    [-REACH, 0, REACH].into_iter().flat_map(move |dz| {
        [-REACH, 0, REACH].map(|dx| ChunkPos::of_block(x.saturating_add(dx), z.saturating_add(dz)))
    })
}

/// The 3 by 3 chunks around the chunk of a change.
fn around(pos: Pos) -> impl Iterator<Item = ChunkPos> {
    let ChunkPos { x, z } = chunk_of(pos);
    (-1..=1).flat_map(move |dz| {
        (-1..=1).map(move |dx| ChunkPos {
            x: x.saturating_add(dx),
            z: z.saturating_add(dz),
        })
    })
}

impl WorldChunks {
    /// Notes that the block at `pos` changed from `old` to `new`.
    pub(super) fn mark_relight(&mut self, pos: Pos, old: u32, new: u32) {
        let lighting = self.providers.lighting.as_ref();
        if lighting.is_some_and(|l| l.changes_light(old, new)) {
            self.light_changes.push(pos);
        }
    }

    /// Brings the light up to date with the changes of the tick and returns the chunks whose
    /// light differs.
    pub(crate) fn relight(&mut self, pool: &Pool) -> Vec<Relit> {
        let changes = std::mem::take(&mut self.light_changes);
        let updates = self.updatable(changes);
        let mut masks = Masks::new();
        self.update_light(&updates, &mut masks);
        self.light_whole(pool, &mut masks);
        masks
            .into_iter()
            .map(|(pos, (sky, block))| Relit { pos, sky, block })
            .collect()
    }

    /// The changes whose light can be updated. The chunks that the others reach are noted to be
    /// lit as a whole.
    fn updatable(&mut self, changes: Vec<Pos>) -> Vec<Pos> {
        let mut per_chunk: BTreeMap<ChunkPos, usize> = BTreeMap::new();
        for &pos in &changes {
            *per_chunk.entry(chunk_of(pos)).or_default() += 1;
        }
        let mut updates = changes;
        loop {
            // An update reads the old light, so none may be near a chunk that waits.
            let (keep, whole): (Vec<Pos>, Vec<Pos>) = updates.into_iter().partition(|&pos| {
                per_chunk.get(&chunk_of(pos)) <= Some(&MOST_UPDATES)
                    && around(pos).all(|c| !self.relight.contains(&c) && self.full(c).is_some())
            });
            if whole.is_empty() {
                return keep;
            }
            self.relight.extend(whole.into_iter().flat_map(reached));
            updates = keep;
        }
    }

    fn update_light(&mut self, changes: &[Pos], masks: &mut Masks) {
        let Some(lighting) = self.providers.lighting.clone() else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        let chunks: BTreeMap<ChunkPos, Arc<Chunk>> = changes
            .iter()
            .flat_map(|&pos| around(pos))
            .filter_map(|c| Some((c, self.full(c)?)))
            .collect();
        let refs: Vec<&Chunk> = chunks.values().map(Arc::as_ref).collect();
        let sections = lighting.update(&refs, changes);
        // Dropped first, so that writing the light copies no chunk for this function.
        drop(refs);
        drop(chunks);
        for section in sections {
            self.set_light(section, masks);
        }
    }

    fn set_light(&mut self, section: LightSection, masks: &mut Masks) {
        let LightSection {
            chunk: pos,
            sky,
            index,
            light,
        } = section;
        let Some(entry) = self.entries.get_mut(&pos) else {
            return;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return;
        };
        let chunk: &mut Chunk = Arc::make_mut(chunk);
        let layer = if sky {
            &mut chunk.light.sky
        } else {
            &mut chunk.light.block
        };
        let Some(slot) = layer.get_mut(index).filter(|_| index < 64) else {
            return;
        };
        *slot = light;
        entry.version += 1;
        entry.written = true;
        let mask = masks.entry(pos).or_default();
        if sky {
            mask.0 |= 1 << index;
        } else {
            mask.1 |= 1 << index;
        }
    }

    /// Lights some of the chunks that wait to be lit as a whole.
    fn light_whole(&mut self, pool: &Pool, masks: &mut Masks) {
        let mut jobs = Vec::new();
        while jobs.len() < PER_TICK {
            let Some(pos) = self.relight.pop_first() else {
                break;
            };
            // A chunk that is not full is lit later, with the new blocks, or is being lit now
            // with the old ones: then it is lit again.
            let needs = self.pipeline.generated();
            if let (Some(chunk), Some(nbrs)) = (self.full(pos), self.neighbours(pos, 1, needs)) {
                jobs.push(Job {
                    pos,
                    chunk,
                    nbrs,
                    light: None,
                });
            } else {
                self.flights.light_changed(pos);
            }
        }
        let Some(lighting) = self.providers.lighting.clone() else {
            return;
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
        for job in jobs {
            self.lit(job, masks);
        }
    }

    fn lit(&mut self, job: Job, masks: &mut Masks) {
        let light = match job.light {
            Some(Ok(light)) => light,
            Some(Err(why)) => {
                tracing::error!(
                    minecraft.world.chunk.position = ?job.pos,
                    exception.message = %why,
                    "a chunk was not lit again"
                );
                return;
            }
            None => return,
        };
        let sky = changed(&job.chunk.light.sky, &light.sky);
        let block = changed(&job.chunk.light.block, &light.block);
        drop(job.chunk);
        if sky == 0 && block == 0 {
            return;
        }
        let Some(entry) = self.entries.get_mut(&job.pos) else {
            return;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return;
        };
        Arc::make_mut(chunk).light = light;
        entry.version += 1;
        entry.written = true;
        let mask = masks.entry(job.pos).or_default();
        (mask.0, mask.1) = (mask.0 | sky, mask.1 | block);
    }
}
