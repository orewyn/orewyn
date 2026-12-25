//! The generation steps and the lighting of a chunk: what each reads, does and changes. When and
//! where they run is in [`flights`](super::flights).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, Dimension, SectionLight, Status, Step};

use super::Providers;
use super::world::WorldChunks;
use crate::model::lighting::Lighting;

#[derive(Clone, Copy)]
enum Action {
    Step(Step),
    Light,
    Finish,
}

/// One step of one chunk, with everything that it reads.
pub(super) struct Job {
    pub pos: ChunkPos,
    action: Action,
    /// The chunk as the step found it.
    pub center: Arc<Chunk>,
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
        self.result = Some(made.unwrap_or_else(|_| Err("the step panicked".to_owned())));
    }

    fn make(&self, engines: &Engines) -> Result<Chunk, String> {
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
        match (self.action, &engines.generator, &engines.lighting) {
            (Action::Step(s), Some(g), _) => {
                let mut chunk = g.generate(ctx, chunk, s.status, &refs)?;
                chunk.status = s.status;
                // Whatever the generator left in the palettes, the chunk is kept, copied, lit,
                // saved and sent in its smallest form.
                chunk.pack();
                Ok(chunk)
            }
            (Action::Light, _, Some(l)) => {
                let light = l.light(ctx, &chunk, &refs)?;
                light
                    .check(chunk.sections.len())
                    .map_err(|e| e.to_string())?;
                chunk.light = light;
                chunk.status = Status::Full;
                Ok(chunk)
            }
            (Action::Finish, ..) => {
                chunk.light = default_light(chunk.dimension);
                chunk.status = Status::Full;
                Ok(chunk)
            }
            _ => Err("the provider for this step is missing".to_owned()),
        }
    }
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
    pub(super) fn job(&self, pos: ChunkPos) -> Option<Job> {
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

    /// Puts the result of a step in its chunk.
    pub(super) fn apply(&mut self, job: Job) {
        let Some(e) = self.entries.get_mut(&job.pos) else {
            return;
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
