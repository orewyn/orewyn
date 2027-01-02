//! The chunks of one world, and the tick that moves them forward.

use crate::model::world_storage::WorldStorage;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::game_rules::GameRules;
use orewyn_shared::world::provider::WorldCtx;
use orewyn_shared::world::{BlockPos, ChunkPos, SavedEntity};

use super::Providers;
use super::entities::Arrived;
use super::entry::Entry;
use super::plan::Pipeline;
use super::settings::Settings;
use super::shape::Shape;
use super::template::Template;
use crate::kernel::boat::Boats;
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

/// The chunks of one world. The sets beside them hold the ones that have work to do, so a
/// tick costs what changed and not what is loaded.
pub struct WorldChunks {
    pub(super) ctx: WorldCtx,
    pub(crate) providers: Providers,
    pub(super) pipeline: Pipeline,
    pub(crate) settings: Settings,
    /// Whether changed chunks are saved between ticks.
    pub(crate) autosave: bool,
    /// A backup copies the files: nothing is written until it is done.
    pub(crate) backing_up: bool,
    pub(super) entries: BTreeMap<ChunkPos, Entry>,
    /// The chunks whose step failed several times in a row.
    pub(super) stuck: BTreeSet<ChunkPos>,
    pub(super) taken: BTreeMap<BlockPos, Vec<u8>>, // gone with blocks that broke this tick
    /// The chunks that players stand in, sorted, each once.
    pub(super) viewers: Vec<ChunkPos>,
    /// What each viewer needs.
    pub(super) shape: Arc<Shape>,
    /// The viewers whose view distance is not the world's, and their shapes by distance.
    pub(super) radii: BTreeMap<ChunkPos, u32>,
    pub(super) shapes: BTreeMap<u32, Arc<Shape>>,
    pub(super) ahead: Vec<super::ahead::Moving>,
    /// The tickets that keep chunks with no viewer.
    pub(crate) kept: super::kept::Kept,
    /// Entries that storage has not been asked for yet.
    pub(super) unloaded: Vec<ChunkPos>,
    /// Entries below the status that is wanted, nearest to a viewer first.
    pub(super) behind: BTreeSet<(u64, ChunkPos)>,
    /// Entries that nobody wants, by the tick from which they may leave memory.
    pub(super) leaving: BTreeSet<(u64, ChunkPos)>,
    /// The chunks whose entities are simulated, once a tick has made the set.
    pub(super) simulated: Option<super::simulated::Simulated>,
    /// Entries that reached `full` since the last report.
    pub(super) ready: BTreeSet<ChunkPos>,
    /// Chunks that the generator finished since the last report.
    pub(super) generated: BTreeSet<ChunkPos>,
    /// Generated chunks that are `full` and have no animals or structure mobs yet.
    pub(crate) newborn: BTreeSet<ChunkPos>,
    /// Chunks whose structure mobs have appeared: a chunk made again after it left has them.
    pub(crate) settled: BTreeSet<ChunkPos>,
    pub(super) inhabited: super::inhabited::Inhabited,
    /// The structures that the spawn cycle has read.
    pub(super) structures: super::structures::Structures,
    pub(crate) tick: u64,
    /// While a plugin sets a block, each change: where and what.
    pub(crate) journal: Option<Vec<(Pos, u32)>>,
    /// Blocks whose change of this tick may have changed light.
    pub(super) light_changes: Vec<Pos>,
    /// Chunks that wait to be lit as a whole.
    pub(super) relight: super::waiting::Waiting,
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
    /// The boats.
    pub(crate) boats: Boats,
    /// The loaded chunks with placed entities.
    pub(super) placed: BTreeSet<ChunkPos>,
    /// What is remembered of armour stands between ticks, by UUID.
    pub(crate) stands: BTreeMap<[u8; 16], crate::kernel::placed::StandState>,
    /// What of the chunks that loaded the kernel has still to take up.
    pub(crate) arrived: Arrived,
    /// The chunks whose entity list the kernel writes, with the stored ones that it does not run.
    pub(super) populated: BTreeMap<ChunkPos, Vec<SavedEntity>>,
    /// Draws what vanilla draws from the random source of a level for explosions.
    pub(crate) blasts: orewyn_random::LegacyRandom,
    pub(crate) live: crate::kernel::blocks::live::LiveState,
    /// What each block state is and who answers for it.
    pub(super) states: super::states::States,
    /// The loaded chunks with circuit blocks.
    pub(super) circuits: super::circuits::Circuits,
    /// The chunks that are held packed, and those on the way there.
    pub(super) away: super::packed::Away,
    /// The writes that wait for the generator.
    pub(super) held: super::held::Held,
    /// What the steps run with.
    pub(super) engines: Arc<super::jobs::Engines>,
    /// The reads of storage under way.
    pub(super) loads: super::loads::Loads,
    /// The steps that run beside the ticks.
    pub(super) flights: super::flights::Flights,
    /// The saves under way.
    pub(super) offtick: super::offtick::Offtick,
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
        let engines = super::jobs::Engines::new(&ctx, &providers);
        let seed = ctx.seed;
        let mut world = Self {
            shape: Arc::new(Shape::new(&pipeline, settings.view_distance)),
            ctx,
            providers,
            pipeline,
            settings,
            autosave: true,
            backing_up: false,
            entries: BTreeMap::new(),
            stuck: BTreeSet::new(),
            viewers: Vec::new(),
            radii: BTreeMap::new(),
            shapes: BTreeMap::new(),
            ahead: Vec::new(),
            kept: super::kept::Kept::default(),
            unloaded: Vec::new(),
            behind: BTreeSet::new(),
            leaving: BTreeSet::new(),
            simulated: None,
            ready: BTreeSet::new(),
            newborn: BTreeSet::new(),
            generated: BTreeSet::new(),
            settled: BTreeSet::new(),
            inhabited: super::inhabited::Inhabited::default(),
            structures: super::structures::Structures::default(),
            tick: 0,
            journal: None,
            light_changes: Vec::new(),
            relight: super::waiting::Waiting::default(),
            template: None,
            sky_darken: 0,
            weather: orewyn_shared::world::weather::WeatherLevels::default(),
            rules: GameRules::default(),
            ticks: WorldTicks::default(),
            links: crate::kernel::portals::Links::default(),
            falls: Fallers::default(),
            taken: BTreeMap::new(),
            carts: Carts::default(),
            boats: Boats::default(),
            placed: BTreeSet::new(),
            stands: BTreeMap::new(),
            arrived: Arrived::default(),
            populated: BTreeMap::new(),
            blasts: orewyn_random::LegacyRandom::new(seed),
            live: crate::kernel::blocks::live::LiveState::default(),
            states: super::states::States::default(),
            circuits: super::circuits::Circuits::default(),
            away: super::packed::Away::default(),
            held: super::held::Held::default(),
            engines,
            loads: super::loads::Loads::default(),
            flights: super::flights::Flights::default(),
            offtick: super::offtick::Offtick::default(),
            save_failures: 0,
            view_changed: false,
        };
        world.find_states();
        world.find_random_states();
        world.find_circuit_states();
        world
    }

    /// Whether the generator's new chunks come with animals.
    pub(crate) fn has_animals(&self) -> bool {
        self.pipeline.animals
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

    /// One tick. `viewers` are the chunks that players stand in, each with its view square of
    /// tickets. With [`Settings::beside_ticks`] chunks are loaded, generated, lit and saved
    /// beside the ticks; without it all of that is done when this returns.
    pub fn tick(&mut self, pool: &Pool, viewers: &[ChunkPos]) -> Report {
        let (mut report, gone) = self.advance_tick(pool, viewers, BTreeMap::new());
        self.unload_and_save(pool, gone, &mut report);
        report
    }

    /// The first half of [`Self::tick`]: the report so far, and the chunks that are due to
    /// leave. The kernel writes their entities into them before [`Self::unload_and_save`].
    pub(crate) fn advance_tick(
        &mut self,
        pool: &Pool,
        viewers: &[ChunkPos],
        radii: BTreeMap<ChunkPos, u32>,
    ) -> (Report, Vec<ChunkPos>) {
        self.tick += 1;
        self.set_viewers(viewers, radii);
        self.stop_looking();
        self.load(pool);
        self.advance(pool);
        self.collect_writes();
        self.take_loads(pool);
        self.take_packed(pool);
        let report = Report {
            ready: std::mem::take(&mut self.ready).into_iter().collect(),
            unloaded: Vec::new(),
            generated: std::mem::take(&mut self.generated).into_iter().collect(),
        };
        (report, self.leaving_now())
    }
}
