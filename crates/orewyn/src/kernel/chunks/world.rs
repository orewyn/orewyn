//! The chunks of one world, and the tick that moves them forward.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::game_rules::GameRules;
use orewyn_shared::world::poi::Point;
use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{Chunk, ChunkPos, Status};

use super::Providers;
use super::plan::Pipeline;
use super::settings::Settings;
use super::template::Template;
use super::tickets::{Shape, Wants};
use crate::kernel::falling::Fallers;
use crate::kernel::minecart::Carts;
use crate::kernel::tick::pool::Pool;
use crate::kernel::ticks::WorldTicks;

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
    /// Its place in [`WorldChunks::behind`]: the squared distance to the nearest viewer.
    pub queued: Option<u64>,
    /// With no viewer: the tick from which it may leave memory.
    pub leaves_at: u64,
    /// Rises with each change; a save records the version that it wrote.
    pub version: u64,
    pub saved: u64,
    pub reported: bool,
    /// Something in it changed: a copy and a read-only world keep it in memory.
    pub written: bool,
    /// The index of its points of interest, made when a query first needs it, once the chunk
    /// is at `full`. A change of a point or of a claim drops it.
    pub points: OnceLock<Vec<Point>>,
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
    /// Whether changed chunks are saved between ticks.
    pub(crate) autosave: bool,
    pub(super) entries: BTreeMap<ChunkPos, Entry>,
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
    /// Generated chunks that are `full` and have no animals yet.
    pub(crate) newborn: BTreeSet<ChunkPos>,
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
            generator.use_storage(&ctx, Arc::clone(storage));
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
            entries: BTreeMap::new(),
            viewers: Vec::new(),
            kept: super::kept::Kept::default(),
            unloaded: Vec::new(),
            behind: BTreeSet::new(),
            leaving: BTreeSet::new(),
            ready: BTreeSet::new(),
            newborn: BTreeSet::new(),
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
            carts: Carts::default(),
            placed: BTreeSet::new(),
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
            self.open_moving(pos);
            self.open_falls(pos);
            self.open_carts(pos);
            self.open_placed(pos);
            self.open_circuits(pos);
        }
    }

    /// Marks a chunk as changed, so that it is saved again.
    pub(crate) fn touch(&mut self, pos: ChunkPos) {
        if let Some(e) = self.entries.get_mut(&pos) {
            e.version += 1;
            e.written = true;
        }
    }
}
