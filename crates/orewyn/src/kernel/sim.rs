//! One world whose blocks tick on demand, with no players, clients or plugins: for the tests
//! that hold a block behaviour to recordings of vanilla, tick by tick.

use std::collections::BTreeSet;
use std::io;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView as _, Pos};
use orewyn_shared::world::provider::WorldCtx;

use crate::kernel::blocks::react::{Reactor, Watched};
use crate::kernel::blocks::write::{Changed, Editor};
use crate::kernel::chunks::{Providers, Settings, WorldChunks};
use crate::kernel::tick::pool::Pool;

/// A world of the given providers that the caller ticks.
pub struct Sim {
    chunks: WorldChunks,
    pool: Pool,
    viewers: Vec<ChunkPos>,
    active: BTreeSet<ChunkPos>,
    changed: Changed,
}

impl Sim {
    /// Loads the `full` chunks of `area`.
    ///
    /// # Errors
    ///
    /// Fails if the pool cannot start, or a chunk of the area does not reach `full`.
    pub fn new(providers: Providers, settings: Settings, area: &[ChunkPos]) -> io::Result<Self> {
        let ctx = WorldCtx {
            world: "sim".to_owned(),
            seed: 0,
            structures: false,
            preset: orewyn_shared::world::Preset::Normal,
        };
        let chunks = WorldChunks::new(ctx, providers, settings);
        let mut sim = Self {
            chunks,
            pool: Pool::new(1)?,
            viewers: area.to_vec(),
            active: area.iter().copied().collect(),
            changed: Changed::default(),
        };
        for _ in 0..100 {
            if area.iter().all(|&c| sim.chunks.full(c).is_some()) {
                return Ok(sim);
            }
            sim.chunks.tick(&sim.pool, &sim.viewers);
        }
        Err(io::Error::other("a chunk did not load"))
    }

    /// The state at a position.
    #[must_use]
    pub fn state(&self, pos: Pos) -> Option<u32> {
        self.chunks.state(pos)
    }

    /// Sets a block as a player or a plugin does: its neighbours react.
    pub fn set(&mut self, pos: Pos, state: u32) {
        let mut editor = Editor {
            chunks: &mut self.chunks,
            changed: &mut self.changed,
        };
        editor.set(pos, state, true);
    }

    /// How many blocks are in the air.
    #[must_use]
    pub fn falling(&self) -> usize {
        self.chunks.falls.iter().count()
    }

    /// One game tick: the chunks, then scheduled ticks and falling blocks.
    pub fn tick(&mut self) {
        self.chunks.tick(&self.pool, &self.viewers);
        let mut deferred = Vec::new();
        Reactor {
            editor: Editor {
                chunks: &mut self.chunks,
                changed: &mut self.changed,
            },
            world: "sim",
            actor: None,
            watched: Watched::default(),
            deferred: &mut deferred,
        }
        .step(&self.active, 0);
        self.changed = Changed::default();
    }
}
