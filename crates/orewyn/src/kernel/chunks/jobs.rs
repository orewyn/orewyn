//! Loading from storage, generation steps and lighting, as pool jobs.

use std::sync::Arc;

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx};
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, Dimension, SectionLight, Status, Step};

use super::Providers;
use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;

#[derive(Clone, Copy)]
enum Action {
    Step(Step),
    Light,
    Finish,
}

struct Job {
    pos: ChunkPos,
    action: Action,
    center: Arc<Chunk>,
    nbrs: Vec<(i8, i8, Arc<Chunk>)>,
    result: Option<Result<Chunk, String>>,
}

/// Full sky light (none where the dimension has no sky) and no block light: what a world with
/// no lighting provider sends.
pub(super) fn default_light(dimension: Dimension) -> ChunkLight {
    let sections = dimension.sections();
    let sky = if dimension.sky_light { 15 } else { 0 };
    ChunkLight {
        sky: vec![SectionLight::Uniform(sky); sections + 2],
        block: vec![SectionLight::Uniform(0); sections + 2],
    }
}

fn run(job: &mut Job, ctx: &WorldCtx, p: &Providers) {
    // ponytail: a step copies its chunk. Upgrade path: move the chunk out of the map when no
    // other job of the tick reads it.
    let mut chunk = (*job.center).clone();
    let refs: Vec<NeighbourRef<'_>> = job
        .nbrs
        .iter()
        .map(|(dx, dz, c)| NeighbourRef {
            dx: *dx,
            dz: *dz,
            chunk: c,
        })
        .collect();
    let sections = chunk.sections.len();
    job.result = Some(match (job.action, &p.generator, &p.lighting) {
        (Action::Step(s), Some(g), _) => g.generate(ctx, chunk, s.status, &refs).map(|mut c| {
            c.status = s.status;
            // Whatever the generator left in the palettes, the chunk is kept, copied, lit,
            // saved and sent in its smallest form.
            c.pack();
            c
        }),
        (Action::Light, _, Some(l)) => l.light(ctx, &chunk, &refs).and_then(|light| {
            light.check(sections).map_err(|e| e.to_string())?;
            chunk.light = light;
            chunk.status = Status::Full;
            Ok(chunk)
        }),
        (Action::Finish, ..) => {
            chunk.light = default_light(chunk.dimension);
            chunk.status = Status::Full;
            Ok(chunk)
        }
        _ => Err("the provider for this step is missing".to_owned()),
    });
}

impl WorldChunks {
    fn action(&self, status: Status) -> Action {
        let step = self
            .pipeline
            .plan
            .as_ref()
            .and_then(|p| p.steps().iter().find(|s| s.status > status));
        match step {
            Some(s) => Action::Step(*s),
            None if self.pipeline.lighting => Action::Light,
            None => Action::Finish,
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
    fn job(&self, pos: ChunkPos) -> Option<Job> {
        let center = self.entries.get(&pos)?.chunk.as_ref()?;
        let action = self.action(center.status);
        let (radius, needs) = match action {
            Action::Step(s) => (s.radius, s.needs),
            Action::Light => (1, self.pipeline.generated()),
            Action::Finish => (0, Status::Empty),
        };
        Some(Job {
            pos,
            action,
            nbrs: self.neighbours(pos, radius, needs)?,
            center: Arc::clone(center),
            result: None,
        })
    }

    /// Runs one step for each chunk that is ready, nearest to a player first, within the budget
    /// of the tick, and applies the results in position order.
    pub(super) fn advance(&mut self, pool: &Pool) {
        self.ran = 0;
        if self.behind.is_empty() {
            return;
        }
        let done = self.run_waves(pool);
        self.ran = u32::try_from(done.len()).unwrap_or(u32::MAX);
        self.apply(done);
    }

    /// Runs the ready steps in waves until the budget is spent, or, in a replay, until the
    /// counted number of jobs has run. A wave is only put together when
    /// it runs, so a long queue costs what the tick gets through. Results wait for the last
    /// wave: every step reads the chunks as they were before the tick.
    fn run_waves(&self, pool: &Pool) -> Vec<Job> {
        let started = crate::kernel::replay::clock::now();
        let wave = pool.workers().saturating_mul(2).max(1);
        let mut done = Vec::new();
        let mut ready = self.behind.iter().filter_map(|(_, pos)| self.job(*pos));
        let most = self.counted.map_or(usize::MAX, |n| n as usize);
        loop {
            let room = wave.min(most - done.len());
            let mut batch: Vec<Job> = ready.by_ref().take(room).collect();
            if batch.is_empty() {
                break;
            }
            pool.map(&mut batch, |j| run(j, &self.ctx, &self.providers));
            done.append(&mut batch);
            let spent = |b| started.elapsed() >= b;
            if self.counted.is_none() && self.settings.job_budget.is_some_and(spent) {
                break;
            }
        }
        done
    }

    fn apply(&mut self, mut done: Vec<Job>) {
        done.sort_by_key(|j| j.pos);
        for job in done {
            let Some(e) = self.entries.get_mut(&job.pos) else {
                continue;
            };
            match job.result {
                Some(Ok(chunk)) => {
                    // From `light` on, vanilla's spawn step has run for the chunk.
                    let new = job.center.status < Status::Light && chunk.status == Status::Full;
                    if new {
                        self.newborn.insert(job.pos);
                        if self.providers.generator.is_some() {
                            self.generated.insert(job.pos);
                        }
                    }
                    e.chunk = Some(Arc::new(chunk));
                    e.version += 1;
                }
                Some(Err(why)) => {
                    tracing::error!(
                        minecraft.world.id = %self.ctx.world,
                        minecraft.world.chunk.position = ?job.pos,
                        exception.message = %why,
                        "a chunk step failed"
                    );
                    e.failed = true;
                }
                None => {}
            }
            self.changed(job.pos);
        }
    }
}
