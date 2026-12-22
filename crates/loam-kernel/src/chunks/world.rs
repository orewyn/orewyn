//! The chunks of one world, and the tick that moves them forward.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use loam_world::behaviour::BlockBehaviour;
use loam_world::provider::{Lighting, WorldCtx, WorldGenerator, WorldStorage};
use loam_world::{Chunk, ChunkPos, Dimension, Formats, Status};

use super::plan::{self, Pipeline};
use crate::tick::pool::Pool;

/// The three providers of a world. A missing one has the defaults of the world config: a void
/// world, chunks kept in memory, full sky light.
#[derive(Clone, Default)]
pub struct Providers {
    /// `loam:world-gen/api`.
    pub generator: Option<Arc<dyn WorldGenerator>>,
    /// `loam:world-storage/api`.
    pub storage: Option<Arc<dyn WorldStorage>>,
    /// `loam:lighting/api`.
    pub lighting: Option<Arc<dyn Lighting>>,
    /// The providers of `loam:block-behaviour/api`, routed by block: the first that claims a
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
    pub blocks: Option<Arc<loam_world::BlockRegistry>>,
    /// The biome ID that an empty chunk has.
    pub biome: u32,
    /// The chunks around a player that it holds tickets for.
    pub view_distance: u32,
    /// Ticks that a chunk with no ticket stays loaded.
    pub unload_delay: u64,
    /// Ticks between saves; 0 saves only when chunks unload and at shutdown.
    pub save_interval: u64,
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

pub(super) struct Entry {
    /// `None` while a job holds it, and before it is loaded.
    pub chunk: Option<Arc<Chunk>>,
    pub loaded: bool,
    /// A chunk that storage could not read: never generated over, never saved.
    pub failed: bool,
    pub wanted_at: u64,
    /// Rises with each change; a save records the version that it wrote.
    pub version: u64,
    pub saved: u64,
    pub reported: bool,
}

/// The chunks of one world.
pub struct WorldChunks {
    pub(super) ctx: WorldCtx,
    pub(crate) providers: Providers,
    pub(super) pipeline: Pipeline,
    pub(super) settings: Settings,
    pub(super) entries: BTreeMap<ChunkPos, Entry>,
    pub(super) tick: u64,
    /// Chunks whose light a block change may have changed.
    pub(super) relight: std::collections::BTreeSet<ChunkPos>,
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
        Self {
            ctx,
            providers,
            pipeline,
            settings,
            entries: BTreeMap::new(),
            tick: 0,
            relight: std::collections::BTreeSet::new(),
        }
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

    /// Every chunk at `full`, for the readers of the world.
    #[must_use]
    pub fn full_chunks(&self) -> BTreeMap<ChunkPos, Arc<Chunk>> {
        self.entries
            .iter()
            .filter_map(|(p, e)| Some((*p, Arc::clone(e.chunk.as_ref()?))))
            .filter(|(_, c)| c.status == Status::Full)
            .collect()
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
        let view = i32::try_from(self.settings.view_distance).unwrap_or(i32::MAX / 4);
        let ticketed = viewers.iter().flat_map(|v| {
            (-view..=view).flat_map(move |dz| {
                (-view..=view).map(move |dx| ChunkPos {
                    x: v.x.saturating_add(dx),
                    z: v.z.saturating_add(dz),
                })
            })
        });
        let need = plan::required(&self.pipeline, ticketed);
        for pos in need.keys() {
            let e = self.entries.entry(*pos).or_insert_with(|| Entry {
                chunk: None,
                loaded: false,
                failed: false,
                wanted_at: 0,
                version: 0,
                saved: 0,
                reported: false,
            });
            e.wanted_at = self.tick;
        }
        self.load(pool);
        self.advance(pool, &need, viewers);
        let mut report = Report::default();
        self.report_ready(&mut report);
        self.unload_and_save(pool, &mut report);
        report
    }

    fn report_ready(&mut self, report: &mut Report) {
        for (pos, e) in &mut self.entries {
            let full = e.chunk.as_ref().is_some_and(|c| c.status == Status::Full);
            if full && !e.reported {
                e.reported = true;
                report.ready.push(*pos);
            }
        }
    }

    /// A chunk of nothing: every block air, every biome the default, not lit.
    pub(super) fn empty_chunk(&self, pos: ChunkPos) -> Chunk {
        let s = &self.settings;
        Chunk::empty(pos, s.dimension, s.formats, s.air, s.biome)
    }
}
