//! The generation steps and the lighting of a chunk: what each reads, does and changes. When and
//! where they run is in [`flights`](super::flights).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    Chunk, ChunkLight, ChunkPos, Dimension, SectionLight, Status, StatusPlan, Step,
};

use super::Providers;
use super::world::WorldChunks;
use crate::model::lighting::Lighting;

#[derive(Clone, Copy)]
pub(super) enum Action {
    Step(Step),
    /// The last job of a chunk: the finishing step of the generator, if it has one, then
    /// its light.
    Light(Option<Step>),
    /// The same in a world without lighting.
    Finish(Option<Step>),
}

/// One step of one chunk, with everything that it reads.
pub(super) struct Job {
    pub pos: ChunkPos,
    pub(super) action: Action,
    /// The chunk as the step found it.
    pub center: Arc<Chunk>,
    pub(super) nbrs: Vec<(i8, i8, Arc<Chunk>)>,
    /// The neighbours that a writing step changed.
    also: Vec<Chunk>,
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

/// What the steps of a world run with. The threads beside the ticks share it.
pub(super) struct Engines {
    ctx: WorldCtx,
    generator: Option<Arc<dyn WorldGenerator>>,
    lighting: Option<Arc<dyn Lighting>>,
}

impl Engines {
    pub(super) fn new(ctx: &WorldCtx, providers: &Providers) -> Arc<Self> {
        Arc::new(Self {
            ctx: ctx.clone(),
            generator: providers.generator.clone(),
            lighting: providers.lighting.clone(),
        })
    }
}

impl Job {
    /// Runs the step. A panic in a provider is a step that failed: it ends neither the thread
    /// nor the instance.
    pub(super) fn run(&mut self, engines: &Engines) {
        let made = catch_unwind(AssertUnwindSafe(|| self.make(engines)));
        let made = made.unwrap_or_else(|_| Err("the step panicked".to_owned()));
        self.result = Some(made.map(|(chunk, also)| {
            self.also = also;
            chunk
        }));
    }

    /// The chunk as the job leaves it, and the neighbours that it changed.
    fn make(&self, engines: &Engines) -> Result<(Chunk, Vec<Chunk>), String> {
        // ponytail: a step copies its chunk. Upgrade path: move the chunk out of the map when no
        // other job of the tick reads it.
        let mut chunk = (*self.center).clone();
        let refs: Vec<NeighbourRef<'_>> = self
            .nbrs
            .iter()
            .map(|(dx, dz, c)| NeighbourRef {
                dx: *dx,
                dz: *dz,
                chunk: c,
            })
            .collect();
        let ctx = &engines.ctx;
        let generator = engines.generator.as_deref();
        let missing = || "the provider for this step is missing".to_owned();
        match self.action {
            Action::Step(s) => {
                let g = generator.ok_or_else(missing)?;
                let mut also = if s.writes {
                    g.generate_around(ctx, chunk, s.status, &refs)?
                } else {
                    vec![g.generate(ctx, chunk, s.status, &refs)?]
                };
                let own = also.iter().position(|c| c.pos == self.pos);
                let mut chunk = also.remove(own.ok_or("the step did not give its chunk")?);
                chunk.status = s.status;
                // Whatever the generator left in the palettes, the chunk is kept, copied, lit,
                // saved and sent in its smallest form.
                chunk.pack();
                also.iter_mut().for_each(Chunk::pack);
                Ok((chunk, also))
            }
            Action::Light(last) | Action::Finish(last) => {
                if let Some(s) = last {
                    let g = generator.ok_or_else(missing)?;
                    chunk = g.generate(ctx, chunk, s.status, &refs)?;
                    chunk.pack();
                }
                chunk.light = match (self.action, &engines.lighting) {
                    (Action::Finish(_), _) => default_light(chunk.dimension),
                    (_, Some(l)) => l.light(ctx, &chunk, &refs)?,
                    _ => return Err(missing()),
                };
                chunk
                    .light
                    .check(chunk.sections.len())
                    .map_err(|e| e.to_string())?;
                chunk.status = Status::Full;
                Ok((chunk, Vec::new()))
            }
        }
    }
}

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
        if let Action::Step(step) = action
            && step.writes
            && self.earlier_writer_waits(pos, step)
        {
            return None;
        }
        Some(Job {
            pos,
            action,
            nbrs: self.neighbours(pos, radius, needs)?,
            center: Arc::clone(center),
            also: Vec::new(),
            result: None,
        })
    }

    /// Puts the result of a step in its chunk.
    pub(super) fn apply(&mut self, job: Job) {
        // A step before this one in the same tick may have written what this one read.
        if !self.is_current(&job) {
            self.changed(job.pos);
            return;
        }
        let result = job
            .result
            .map(|made| made.map(|c| self.with_heights(Arc::new(c))));
        let Some(e) = self.entries.get_mut(&job.pos) else {
            return;
        };
        match result {
            Some(Ok(chunk)) => {
                // From `light` on, vanilla's spawn step has run for the chunk.
                let new = job.center.status < Status::Light && chunk.status == Status::Full;
                if new {
                    self.newborn.insert(job.pos);
                    if self.providers.generator.is_some() {
                        self.generated.insert(job.pos);
                    }
                }
                e.chunk = Some(chunk);
                e.version += 1;
                self.step_done(job.pos);
                self.write_around(job.also);
            }
            Some(Err(why)) => self.step_failed(job.pos, &why),
            None => {}
        }
        self.changed(job.pos);
    }
}
