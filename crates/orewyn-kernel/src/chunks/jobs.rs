//! The generation steps and the lighting of a chunk: what each does and changes. Which one a chunk
//! can take is in [`ready`](super::ready), and when and where they run in
//! [`flights`](super::flights).

use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, ChunkLight, ChunkPos, Dimension, SectionLight, Status, Step};

use super::Providers;
use super::tiles::Tile;
use super::world::WorldChunks;
use super::writes::lit_beside;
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

/// The neighbours of a chunk as a provider reads them.
pub(super) fn refs(nbrs: &[(i8, i8, Arc<Chunk>)]) -> Vec<NeighbourRef<'_>> {
    nbrs.iter()
        .map(|(dx, dz, chunk)| NeighbourRef {
            dx: *dx,
            dz: *dz,
            chunk,
        })
        .collect()
}

/// One step of one chunk, with everything that it reads.
pub(super) struct Job {
    pub pos: ChunkPos,
    pub(super) action: Action,
    /// The chunk as the step found it.
    pub center: Arc<Chunk>,
    pub(super) nbrs: Vec<(i8, i8, Arc<Chunk>)>,
    /// The chunks that take a writing step, `pos` first. Empty for any other step.
    centres: Vec<ChunkPos>,
    result: Option<Result<Made, String>>,
}

/// What a step made.
enum Made {
    /// The chunk of the step, and the chunks around it to light again.
    One(Arc<Chunk>, BTreeSet<ChunkPos>),
    /// The centres of a writing step, and the chunks around them that it changed.
    Tile(Vec<Chunk>),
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
    pub(super) fn new(action: Action, pos: ChunkPos, center: Arc<Chunk>, tile: Tile) -> Self {
        Self {
            pos,
            action,
            center,
            nbrs: tile.nbrs,
            centres: tile.centres,
            result: None,
        }
    }

    /// Runs the step. A panic in a provider is a step that failed: it ends neither the thread
    /// nor the instance.
    pub(super) fn run(&mut self, engines: &Engines) {
        let made = catch_unwind(AssertUnwindSafe(|| self.make(engines)));
        let made = made.unwrap_or_else(|_| Err("the step panicked".to_owned()));
        self.result = Some(made);
    }

    fn make(&self, engines: &Engines) -> Result<Made, String> {
        // The clone shares every part with the chunk of the world, which readers may hold: the
        // step copies only the parts that it writes.
        let mut chunk = (*self.center).clone();
        let near = refs(&self.nbrs);
        let ctx = &engines.ctx;
        let generator = engines.generator.as_deref();
        let missing = || "the provider for this step is missing".to_owned();
        match self.action {
            Action::Step(s) => {
                let g = generator.ok_or_else(missing)?;
                if s.writes {
                    return self.make_tile(g, ctx, s);
                }
                let mut chunk = g.generate(ctx, chunk, s.status, &near)?;
                chunk.status = s.status;
                // Whatever the generator left in the palettes, the chunk is kept, copied, lit,
                // saved and sent in its smallest form.
                chunk.pack();
                Ok(Made::One(Arc::new(chunk), BTreeSet::new()))
            }
            Action::Light(last) | Action::Finish(last) => {
                if let Some(s) = last {
                    let g = generator.ok_or_else(missing)?;
                    chunk = g.generate(ctx, chunk, s.status, &near)?;
                    chunk.pack();
                }
                chunk.light = match (self.action, &engines.lighting) {
                    (Action::Finish(_), _) => default_light(chunk.dimension),
                    (_, Some(l)) => l.light(ctx, &chunk, &near)?,
                    _ => return Err(missing()),
                }
                .into();
                chunk
                    .light
                    .check(chunk.sections.len())
                    .map_err(|e| e.to_string())?;
                chunk.status = Status::Full;
                let lighting = engines.lighting.as_deref().filter(|_| last.is_some());
                let beside = lighting.map(|l| lit_beside(l, &self.center, &chunk));
                Ok(Made::One(Arc::new(chunk), beside.unwrap_or_default()))
            }
        }
    }

    fn make_tile(
        &self,
        generator: &dyn WorldGenerator,
        ctx: &WorldCtx,
        step: Step,
    ) -> Result<Made, String> {
        let near = self.nbrs.iter().map(|(_, _, c)| c.as_ref());
        let region: Vec<&Chunk> = std::iter::once(self.center.as_ref()).chain(near).collect();
        let mut made = generator.generate_tile(ctx, &region, &self.centres, step)?;
        let gave = |centre: &ChunkPos| made.iter().any(|c| c.pos == *centre);
        if !self.centres.iter().all(gave) {
            return Err("the step did not give its chunk".to_owned());
        }
        made.iter_mut().for_each(Chunk::pack);
        Ok(Made::Tile(made))
    }
}

impl WorldChunks {
    /// Puts the result of a step in its chunk.
    pub(super) fn apply(&mut self, job: Job) {
        // A step before this one in the same tick may have written what this one read.
        if !self.is_current(&job) {
            self.changed(job.pos);
            return;
        }
        match job.result {
            Some(Ok(Made::Tile(made))) => {
                if let Action::Step(step) = job.action {
                    self.write_tile(&job.centres, step.status, made);
                }
            }
            Some(Ok(Made::One(chunk, beside))) => {
                // From `light` on, vanilla's spawn step has run for the chunk.
                let new = job.center.status < Status::Light && chunk.status == Status::Full;
                if new {
                    self.newborn.insert(job.pos);
                    if self.providers.generator.is_some() {
                        self.generated.insert(job.pos);
                    }
                }
                self.put(job.pos, chunk);
                self.step_done(job.pos);
                self.light_again(beside.into_iter());
            }
            Some(Err(why)) => self.step_failed(job.pos, &why),
            None => {}
        }
        self.changed(job.pos);
    }
}
