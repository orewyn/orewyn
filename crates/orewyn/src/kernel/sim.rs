//! One world whose blocks tick on demand, with no players, clients or plugins: for the tests
//! that hold a block behaviour to recordings of vanilla, tick by tick.

use crate::kernel::blocks::toucher::Toucher;
use crate::kernel::minecart::{Cart, block_of};
use crate::kernel::projectiles::{Blocks, Flight, Hit};
use std::collections::BTreeSet;
use std::io;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView as _, Moving, Pos, TouchBox};
use orewyn_shared::world::provider::WorldCtx;

use crate::kernel::blocks::react::{Reactor, Watched};
use crate::kernel::blocks::write::{Changed, Editor};
use crate::kernel::chunks::{Providers, Settings, WorldChunks};
use crate::kernel::inventory::transfer;
use crate::kernel::tick::pool::Pool;
use crate::model::item::{ContainerData, ItemData};

/// A world of the given providers that the caller ticks.
pub struct Sim {
    chunks: WorldChunks,
    pool: Pool,
    viewers: Vec<ChunkPos>,
    active: BTreeSet<ChunkPos>,
    changed: Changed,
    shots: Vec<Flight>,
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
            shots: Vec::new(),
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

    /// The moving block at a position.
    #[must_use]
    pub fn moving(&self, pos: Pos) -> Option<Moving> {
        self.chunks.moving(pos)
    }

    /// Sets a block as a player or a plugin does: its neighbours react.
    pub fn set(&mut self, pos: Pos, state: u32) {
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        editor.set(pos, state, true);
    }

    /// Knows items and block entities, which containers and comparators need.
    pub fn set_items(&mut self, items: Arc<ItemData>) {
        self.chunks.live.items = Some(items);
    }

    /// Fills the slots of the container at `pos`.
    pub fn fill(&mut self, pos: Pos, data: &ContainerData) {
        transfer::fill(&mut self.chunks, &mut self.changed, pos, data);
    }

    /// Disables the slots of the crafter at `pos`, one bit for each.
    pub fn disable(&mut self, pos: Pos, slots: u16) {
        transfer::disable(&mut self.chunks, &mut self.changed, pos, slots);
    }

    /// What the container block at `pos` holds.
    #[must_use]
    pub fn contents(&mut self, pos: Pos) -> ContainerData {
        transfer::contents(&mut self.chunks, &mut self.changed, pos)
    }

    /// Places a block as a player does.
    pub fn place(&mut self, pos: Pos, state: u32) {
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        let mut state = state;
        editor.live(state, |live, level| {
            state = live.placement_state(level, pos, state);
        });
        editor.set(pos, state, true);
        editor.live(state, |live, level| live.placed_by(level, pos));
    }

    /// Uses the block at `pos` as a player who looks toward `yaw` does.
    pub fn use_block(&mut self, pos: Pos, yaw: f32) {
        let click = orewyn_shared::world::behaviour::Click::looking(yaw);
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        let Some(state) = editor.chunks.state(pos) else {
            return;
        };
        editor.live(state, |live, level| {
            live.use_block(level, pos, click);
        });
    }

    /// Lets `count` living entities as large as the block stand in it at `pos`, which touch it
    /// from the next tick on.
    pub fn stand(&mut self, pos: Pos, count: u32) {
        if count == 0 {
            self.chunks.live.touching.remove(&pos);
            return;
        }
        let min = pos.map(f64::from);
        let toucher = Toucher {
            min,
            max: min.map(|v| v + 1.0),
            living: true,
            minecart: false,
            arrow: false,
        };
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        self.chunks.live.touching.insert(pos, vec![toucher; count]);
    }

    /// Puts a minecart into the block at `pos`, which then rides as any cart does.
    pub fn summon_cart(&mut self, position: [f64; 3], velocity: [f64; 3]) {
        let mut cart = Cart::at(position);
        cart.velocity = velocity;
        self.chunks.carts.add(cart);
    }

    /// Takes away the minecarts in the block at `pos`.
    pub fn remove_carts(&mut self, pos: Pos) {
        let here: Vec<u64> = self
            .chunks
            .carts
            .iter()
            .filter(|(_, c)| block_of(c.position) == pos)
            .map(|(id, _)| id)
            .collect();
        for id in here {
            self.chunks.carts.take(id);
        }
    }

    /// The position and velocity of each minecart, in the order in which they appeared.
    #[must_use]
    pub fn carts(&self) -> Vec<([f64; 3], [f64; 3], f32)> {
        self.chunks
            .carts
            .iter()
            .map(|(_, c)| (c.position, c.velocity, c.yaw))
            .collect()
    }

    /// Lets a projectile fly from the next tick on.
    pub fn shoot(&mut self, flight: Flight) {
        self.shots.push(flight);
    }

    /// Takes away the projectiles that reach into the block at `pos`.
    pub fn remove_shots(&mut self, pos: Pos) {
        let block = TouchBox {
            min: [0.0; 3],
            max: [1.0; 3],
        };
        self.shots
            .retain(|s| !Toucher::arrow(s.body()).reaches(pos, block));
    }

    /// Moves the projectiles, as a world without players and mobs does.
    fn fly(&mut self) {
        let Some(physics) = self.chunks.providers.physics.clone() else {
            return;
        };
        let chunks = &mut self.chunks;
        let changed = &mut self.changed;
        self.shots.retain_mut(|shot| {
            let hit = shot.advance(&Blocks(chunks), &*physics, &[]);
            if let Some(Hit::Block(struck)) = hit {
                Editor::new(chunks, changed).struck(struck, shot.is_arrow());
                return shot.is_arrow();
            }
            true
        });
    }

    fn touch(&mut self) {
        let arrows = self.shots.iter().filter(|s| s.is_arrow());
        let arrows = arrows.map(|s| Toucher::arrow(s.body()));
        Editor::new(&mut self.chunks, &mut self.changed).touch_moved(arrows);
    }

    /// The output that the comparator at `pos` stores.
    #[must_use]
    pub fn comparator_output(&self, pos: Pos) -> u8 {
        self.chunks.comparator_output(pos)
    }

    /// The world as a live block sees it, to query it as one does.
    #[must_use]
    pub fn level(&mut self) -> impl orewyn_shared::world::behaviour::BlockLevel + '_ {
        Editor::new(&mut self.chunks, &mut self.changed)
    }

    /// How many blocks are in the air.
    #[must_use]
    pub fn falling(&self) -> usize {
        self.chunks.falls.iter().count()
    }

    /// One game tick: the chunks, then scheduled ticks, falling blocks, projectiles and hoppers.
    pub fn tick(&mut self) {
        self.chunks.tick(&self.pool, &self.viewers);
        self.touch();
        let mut deferred = Vec::new();
        Reactor {
            editor: Editor::new(&mut self.chunks, &mut self.changed),
            world: "sim",
            actor: None,
            watched: Watched::default(),
            deferred: &mut deferred,
        }
        .step(&self.active, &self.active, 0);
        self.fly();
        self.touch();
        Editor::new(&mut self.chunks, &mut self.changed).entities_inside();
        transfer::tick_simulated(&mut self.chunks, &mut self.changed);
        self.changed = Changed::default();
    }
}
