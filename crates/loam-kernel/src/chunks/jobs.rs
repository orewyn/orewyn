//! Loading from storage, generation steps and lighting, as pool jobs.

use std::collections::BTreeMap;
use std::sync::Arc;

use loam_world::provider::{NeighbourRef, WorldCtx};
use loam_world::{Chunk, ChunkLight, ChunkPos, Dimension, SectionLight, Status, Step};

use super::world::{Providers, WorldChunks};
use crate::tick::pool::Pool;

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
fn default_light(dimension: Dimension) -> ChunkLight {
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
    fn neighbours(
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

    /// Runs one step for each chunk that is ready, nearest to a player first, within the budget
    /// of the tick, and applies the results in position order.
    pub(super) fn advance(
        &mut self,
        pool: &Pool,
        need: &BTreeMap<ChunkPos, Status>,
        viewers: &[ChunkPos],
    ) {
        let mut jobs: Vec<(i64, Job)> = Vec::new();
        for (pos, want) in need {
            let Some(e) = self.entries.get(pos).filter(|e| e.loaded && !e.failed) else {
                continue;
            };
            let Some(center) = e.chunk.as_ref().filter(|c| c.status < *want) else {
                continue;
            };
            let action = self.action(center.status);
            let (radius, needs) = match action {
                Action::Step(s) => (s.radius, s.needs),
                Action::Light => (1, self.pipeline.generated()),
                Action::Finish => (0, Status::Empty),
            };
            let Some(nbrs) = self.neighbours(*pos, radius, needs) else {
                continue;
            };
            let near = viewers
                .iter()
                .map(|v| {
                    let (dx, dz) = (i64::from(v.x - pos.x), i64::from(v.z - pos.z));
                    dx * dx + dz * dz
                })
                .min()
                .unwrap_or(0);
            let center = Arc::clone(center);
            jobs.push((
                near,
                Job {
                    pos: *pos,
                    action,
                    center,
                    nbrs,
                    result: None,
                },
            ));
        }
        jobs.sort_by_key(|(near, j)| (*near, j.pos));
        let done = self.run_waves(pool, jobs.into_iter().map(|(_, j)| j).collect());
        self.apply(done);
    }

    fn run_waves(&self, pool: &Pool, jobs: Vec<Job>) -> Vec<Job> {
        let started = crate::replay::clock::now();
        let wave = pool.workers().saturating_mul(2).max(1);
        let mut done = Vec::with_capacity(jobs.len());
        let mut queue = jobs.into_iter().peekable();
        while queue.peek().is_some() {
            let mut batch: Vec<Job> = queue.by_ref().take(wave).collect();
            pool.map(&mut batch, |j| run(j, &self.ctx, &self.providers));
            done.append(&mut batch);
            if self
                .settings
                .job_budget
                .is_some_and(|b| started.elapsed() >= b)
            {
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
                    e.chunk = Some(Arc::new(chunk));
                    e.version += 1;
                }
                Some(Err(why)) => {
                    tracing::error!(world = %self.ctx.world, chunk = ?job.pos, "a chunk step failed: {why}");
                    e.failed = true;
                }
                None => {}
            }
        }
    }
}
