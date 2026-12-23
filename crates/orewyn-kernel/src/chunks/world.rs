//! The chunks of one world, and the tick that moves them forward.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use orewyn_world::behaviour::BlockBehaviour;
use orewyn_world::provider::{Lighting, WorldCtx, WorldGenerator, WorldStorage};
use orewyn_world::{Chunk, ChunkPos, Dimension, Formats, Status};

use super::plan::Pipeline;
use super::template::Template;
use super::tickets::{Shape, Wants};
use crate::tick::pool::Pool;
use crate::ticks::WorldTicks;

/// The three providers of a world. A missing one has the defaults of the world config: a void
/// world, chunks kept in memory, full sky light.
#[derive(Clone, Default)]
pub struct Providers {
    /// `orewyn:world-gen/api`.
    pub generator: Option<Arc<dyn WorldGenerator>>,
    /// `orewyn:world-storage/api`.
    pub storage: Option<Arc<dyn WorldStorage>>,
    /// `orewyn:lighting/api`.
    pub lighting: Option<Arc<dyn Lighting>>,
    /// The providers of `orewyn:block-behaviour/api`, routed by block: the first that claims a
    /// block answers for it.
    pub blocks: Vec<Arc<dyn BlockBehaviour>>,
}

/// How a world loads its chunks.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The vertical extent of the world.
    pub dimension: Dimension,
    /// How containers are stored in chunks that the kernel makes.
    pub formats: Formats,
    /// The block state ID of air, for the chunks that the kernel makes.
    pub air: u32,
    /// The block states, for the names that plugins use.
    pub blocks: Option<Arc<orewyn_world::BlockRegistry>>,
    /// The biome ID that an empty chunk has.
    pub biome: u32,
    /// The chunks around a player that it holds tickets for.
    pub view_distance: u32,
    /// Ticks that a chunk with no ticket stays loaded.
    pub unload_delay: u64,
    /// Ticks between saves; 0 saves only when chunks unload and at shutdown.
    pub save_interval: u64,
    /// Never saves: changed chunks stay in memory until the world is dropped.
    pub read_only: bool,
    /// How long the jobs of one tick may run; `None` runs every job that is ready.
    pub job_budget: Option<Duration>,
}

/// What changed in a tick, for the code that sends chunks to clients.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Chunks that reached `full` in this tick, in position order.
    pub ready: Vec<ChunkPos>,
    /// Chunks that left memory in this tick, in position order.
    pub unloaded: Vec<ChunkPos>,
}

#[derive(Default)]
#[allow(clippy::struct_excessive_bools, reason = "four independent facts")]
pub(super) struct Entry {
    /// `None` before it is loaded, and when storage could not read it.
    pub chunk: Option<Arc<Chunk>>,
    pub loaded: bool,
    /// A chunk that storage could not read: never generated over, never saved.
    pub failed: bool,
    /// Who wants the chunk, and at which status.
    pub wants: Wants,
    /// The entry's place in [`WorldChunks::behind`] while it is there: the square of the
    /// distance to the nearest viewer.
    pub queued: Option<u64>,
    /// With no viewer: the tick from which it may leave memory.
    pub leaves_at: u64,
    /// Rises with each change; a save records the version that it wrote.
    pub version: u64,
    pub saved: u64,
    pub reported: bool,
    /// Something in it changed: a copy and a read-only world keep it in memory.
    pub written: bool,
}

impl Entry {
    /// Whether a step can still bring the chunk closer to the status that is wanted.
    pub fn is_behind(&self) -> bool {
        !self.failed
            && self
                .wants
                .status()
                .is_some_and(|w| self.chunk.as_ref().is_none_or(|c| c.status < w))
    }
}

/// The chunks of one world.
///
/// The sets beside the chunks hold the ones that have work to do, so a tick costs what changed
/// and not what is loaded.
pub struct WorldChunks {
    pub(super) ctx: WorldCtx,
    pub(crate) providers: Providers,
    pub(super) pipeline: Pipeline,
    pub(super) settings: Settings,
    pub(super) entries: BTreeMap<ChunkPos, Entry>,
    /// The chunks that players stand in, sorted, each once.
    pub(super) viewers: Vec<ChunkPos>,
    /// What each viewer needs.
    pub(super) shape: Shape,
    /// Entries that storage has not been asked for yet.
    pub(super) unloaded: Vec<ChunkPos>,
    /// Entries below the status that is wanted, nearest to a viewer first.
    pub(super) behind: BTreeSet<(u64, ChunkPos)>,
    /// Entries that nobody wants, by the tick from which they may leave memory.
    pub(super) leaving: BTreeSet<(u64, ChunkPos)>,
    /// Entries that reached `full` since the last report.
    pub(super) ready: BTreeSet<ChunkPos>,
    pub(crate) tick: u64,
    /// Chunks whose light a block change may have changed.
    pub(super) relight: BTreeSet<ChunkPos>,
    /// The template that this world is a copy of.
    pub(super) template: Option<Arc<Template>>,
    /// How much the time of day darkens the sky; `ponytail:` always day. Upgrade path: the
    /// growth rules of 0.2.3 set it from the world clock.
    pub(super) sky_darken: u8,
    /// Scheduled and random ticks.
    pub(crate) ticks: WorldTicks,
    /// Where the portals of this world lead.
    pub(super) links: crate::portals::Links,
    /// In a replay: the jobs of the next tick, in place of the budget.
    pub(super) counted: Option<u32>,
    /// The jobs that the last tick ran.
    pub(super) ran: u32,
}

impl WorldChunks {
    /// Chunks for a world. The generator's plan is read once, here.
    #[must_use]
    pub fn new(ctx: WorldCtx, providers: Providers, settings: Settings) -> Self {
        let plan = providers.generator.as_ref().map(|g| g.plan(&ctx));
        let pipeline = Pipeline {
            plan,
            lighting: providers.lighting.is_some(),
        };
        let mut world = Self {
            shape: Shape::new(&pipeline, settings.view_distance),
            ctx,
            providers,
            pipeline,
            settings,
            entries: BTreeMap::new(),
            viewers: Vec::new(),
            unloaded: Vec::new(),
            behind: BTreeSet::new(),
            leaving: BTreeSet::new(),
            ready: BTreeSet::new(),
            tick: 0,
            relight: BTreeSet::new(),
            template: None,
            sky_darken: 0,
            ticks: WorldTicks::default(),
            links: crate::portals::Links::default(),
            counted: None,
            ran: 0,
        };
        world.find_random_states();
        world
    }

    /// Makes the next tick run `jobs` chunk jobs, whatever the clock says.
    pub(crate) fn replay_jobs(&mut self, jobs: u32) {
        self.counted = Some(jobs);
    }

    /// The chunk at `pos` if it is at `full`.
    #[must_use]
    pub fn full(&self, pos: ChunkPos) -> Option<Arc<Chunk>> {
        let c = self.entries.get(&pos)?.chunk.as_ref()?;
        (c.status == Status::Full).then(|| Arc::clone(c))
    }

    /// The chunk at `pos` at any status.
    #[must_use]
    pub fn get(&self, pos: ChunkPos) -> Option<Arc<Chunk>> {
        self.entries.get(&pos)?.chunk.clone()
    }

    /// The chunks around a player that it holds tickets for.
    #[must_use]
    pub fn view_distance(&self) -> u32 {
        self.settings.view_distance
    }

    /// How many chunks are in memory.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether no chunk is in memory.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// One tick. `viewers` are the chunks that players stand in; each holds the tickets of its
    /// view square. Jobs run on the pool and their results are applied before this returns.
    pub fn tick(&mut self, pool: &Pool, viewers: &[ChunkPos]) -> Report {
        self.tick += 1;
        self.set_viewers(viewers);
        self.load(pool);
        self.advance(pool);
        let mut report = Report {
            ready: std::mem::take(&mut self.ready).into_iter().collect(),
            unloaded: Vec::new(),
        };
        self.unload_and_save(pool, &mut report);
        report
    }

    /// Books a chunk that changed: whether it still has steps to take, and whether it is new at
    /// `full`.
    pub(super) fn changed(&mut self, pos: ChunkPos) {
        self.requeue(pos);
        let Some(e) = self.entries.get_mut(&pos) else {
            return;
        };
        let full = e.chunk.as_ref().is_some_and(|c| c.status == Status::Full);
        if full && !e.reported {
            e.reported = true;
            self.ready.insert(pos);
            self.open_ticks(pos);
        }
    }

    /// Marks a chunk as changed, so that it is saved again.
    pub(crate) fn touch(&mut self, pos: ChunkPos) {
        if let Some(e) = self.entries.get_mut(&pos) {
            e.version += 1;
            e.written = true;
        }
    }

    /// A chunk of nothing: every block air, every biome the default, not lit.
    pub(super) fn empty_chunk(&self, pos: ChunkPos) -> Chunk {
        let s = &self.settings;
        Chunk::empty(pos, s.dimension, s.formats, s.air, s.biome)
    }
}
