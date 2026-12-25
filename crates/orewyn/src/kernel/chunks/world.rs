//! The chunks of one world, and the tick that moves them forward.

use crate::model::world_storage::WorldStorage;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::game_rules::GameRules;
use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos, SavedEntity, Status};

use super::Providers;
use super::entry::Entry;
use super::plan::Pipeline;
use super::settings::Settings;
use super::template::Template;
use super::tickets::Shape;
use crate::kernel::{falling::Fallers, minecart::Carts, tick::pool::Pool, ticks::WorldTicks};

/// What changed in a tick, for the code that sends chunks to clients.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Chunks that reached `full` in this tick, in position order.
    pub ready: Vec<ChunkPos>,
    /// Chunks that left memory in this tick, in position order.
    pub unloaded: Vec<ChunkPos>,
    /// The chunks of `ready` that the generator made or finished, in position order.
    pub generated: Vec<ChunkPos>,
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
    /// Whether changed chunks are saved between ticks.
    pub(crate) autosave: bool,
    /// A backup copies the files: nothing is written until it is done.
    pub(crate) backing_up: bool,
    pub(super) entries: BTreeMap<ChunkPos, Entry>,
    pub(super) taken: BTreeMap<BlockPos, Vec<u8>>, // gone with blocks that broke this tick
    /// The chunks that players stand in, sorted, each once.
    pub(super) viewers: Vec<ChunkPos>,
    /// What each viewer needs.
    pub(super) shape: Arc<Shape>,
    /// The tickets that keep chunks with no viewer.
    pub(crate) kept: super::kept::Kept,
    /// Entries that storage has not been asked for yet.
    pub(super) unloaded: Vec<ChunkPos>,
    /// Entries below the status that is wanted, nearest to a viewer first.
    pub(super) behind: BTreeSet<(u64, ChunkPos)>,
    /// Entries that nobody wants, by the tick from which they may leave memory.
    pub(super) leaving: BTreeSet<(u64, ChunkPos)>,
    /// Entries that reached `full` since the last report.
    pub(super) ready: BTreeSet<ChunkPos>,
    /// Chunks that the generator finished since the last report.
    pub(super) generated: BTreeSet<ChunkPos>,
    /// Generated chunks that are `full` and have no animals or structure mobs yet.
    pub(crate) newborn: BTreeSet<ChunkPos>,
    /// Chunks whose structure mobs have appeared. A read-only or temporary world generates a
    /// chunk again after it unloads it, and its mobs are still there.
    pub(crate) settled: BTreeSet<ChunkPos>,
    /// The structures that the spawn cycle has read.
    pub(super) structures: super::structures::Structures,
    pub(crate) tick: u64,
    /// Blocks whose change of this tick may have changed light.
    pub(super) light_changes: Vec<Pos>,
    /// Chunks that wait to be lit as a whole.
    pub(super) relight: BTreeSet<ChunkPos>,
    /// The template that this world is a copy of.
    pub(super) template: Option<Arc<Template>>,
    /// The sky darkening by the time of day; `ponytail:` always day, until growth sets it.
    pub(super) sky_darken: u8,
    /// The rain and thunder of the world, clear where its dimension has none.
    pub(super) weather: orewyn_shared::world::weather::WeatherLevels,
    /// The game rules that the behaviours of blocks read.
    pub(super) rules: GameRules,
    /// Scheduled and random ticks.
    pub(crate) ticks: WorldTicks,
    /// Where the portals of this world lead.
    pub(super) links: crate::kernel::portals::Links,
    /// The blocks in the air.
    pub(crate) falls: Fallers,
    /// The minecarts.
    pub(crate) carts: Carts,
    /// The loaded chunks with placed entities.
    pub(super) placed: BTreeSet<ChunkPos>,
    /// The chunks whose stored entities the kernel has still to take up.
    pub(super) arrived: Vec<ChunkPos>,
    /// The chunks whose entity list the kernel writes, each with the stored ones that it
    /// does not run.
    pub(super) populated: BTreeMap<ChunkPos, Vec<SavedEntity>>,
    /// Draws what vanilla draws from the random source of a level for explosions.
    pub(crate) blasts: crate::kernel::path::JavaRandom,
    pub(crate) live: crate::kernel::blocks::live::LiveState,
    /// The loaded chunks with circuit blocks.
    pub(super) circuits: super::circuits::Circuits,
    /// The writes that wait for the generator.
    pub(super) held: super::held::Held,
    /// In a replay: the jobs of the next tick, in place of the budget.
    pub(super) counted: Option<u32>,
    /// The jobs that the last tick ran.
    pub(super) ran: u32,
    /// Saves that failed since they were last counted.
    pub(super) save_failures: u64,
    /// Whether the view distance changed since the world loaded.
    pub(super) view_changed: bool,
}

impl WorldChunks {
    /// Chunks for a world. The generator's plan is read once, here.
    #[must_use]
    pub fn new(ctx: WorldCtx, providers: Providers, settings: Settings) -> Self {
        if let (Some(generator), Some(storage)) = (&providers.generator, &providers.storage) {
            generator.use_storage(&ctx, Arc::<dyn WorldStorage>::clone(storage));
        }
        let pipeline = Pipeline::new(&providers, &ctx);
        let seed = ctx.seed.cast_unsigned();
        let mut world = Self {
            shape: Arc::new(Shape::new(&pipeline, settings.view_distance)),
            ctx,
            providers,
            pipeline,
            settings,
            autosave: true,
            backing_up: false,
            entries: BTreeMap::new(),
            viewers: Vec::new(),
            kept: super::kept::Kept::default(),
            unloaded: Vec::new(),
            behind: BTreeSet::new(),
            leaving: BTreeSet::new(),
            ready: BTreeSet::new(),
            newborn: BTreeSet::new(),
            generated: BTreeSet::new(),
            settled: BTreeSet::new(),
            structures: super::structures::Structures::default(),
            tick: 0,
            light_changes: Vec::new(),
            relight: BTreeSet::new(),
            template: None,
            sky_darken: 0,
            weather: orewyn_shared::world::weather::WeatherLevels::default(),
            rules: GameRules::default(),
            ticks: WorldTicks::default(),
            links: crate::kernel::portals::Links::default(),
            falls: Fallers::default(),
            taken: BTreeMap::new(),
            carts: Carts::default(),
            placed: BTreeSet::new(),
            arrived: Vec::new(),
            populated: BTreeMap::new(),
            blasts: crate::kernel::path::JavaRandom::new(seed),
            live: crate::kernel::blocks::live::LiveState::default(),
            circuits: super::circuits::Circuits::default(),
            held: super::held::Held::default(),
            counted: None,
            ran: 0,
            save_failures: 0,
            view_changed: false,
        };
        world.find_random_states();
        world.find_circuit_states();
        world
    }

    /// Whether the generator's new chunks come with animals.
    pub(crate) fn has_animals(&self) -> bool {
        self.pipeline.animals
    }

    /// The chunk at `pos` if it is at `full`.
    #[must_use]
    pub fn full(&self, pos: ChunkPos) -> Option<Arc<Chunk>> {
        let c = self.entries.get(&pos)?.chunk.as_ref()?;
        (c.status == Status::Full).then(|| Arc::clone(c))
    }

    /// Where the chunks at `full` are.
    pub(crate) fn full_positions(&self) -> impl Iterator<Item = ChunkPos> {
        let full = |(&pos, e): (&ChunkPos, &Entry)| {
            (e.chunk.as_ref()?.status == Status::Full).then_some(pos)
        };
        self.entries.iter().filter_map(full)
    }

    /// The chunk at `pos` at any status.
    #[must_use]
    pub fn get(&self, pos: ChunkPos) -> Option<Arc<Chunk>> {
        self.entries.get(&pos)?.chunk.clone()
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
        let (mut report, gone) = self.advance_tick(pool, viewers);
        self.unload_and_save(pool, gone, &mut report);
        report
    }

    /// The first half of [`Self::tick`]: the report so far, and the chunks that are due to
    /// leave. The kernel writes their entities into them before [`Self::unload_and_save`].
    pub(crate) fn advance_tick(
        &mut self,
        pool: &Pool,
        viewers: &[ChunkPos],
    ) -> (Report, Vec<ChunkPos>) {
        self.tick += 1;
        self.set_viewers(viewers);
        self.load(pool);
        self.advance(pool);
        let report = Report {
            ready: std::mem::take(&mut self.ready).into_iter().collect(),
            unloaded: Vec::new(),
            generated: std::mem::take(&mut self.generated).into_iter().collect(),
        };
        (report, self.leaving_now())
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
            self.open_moving(pos);
            self.open_falls(pos);
            self.open_carts(pos);
            self.open_placed(pos);
            self.open_entities(pos);
            self.open_circuits(pos);
        }
    }
}
