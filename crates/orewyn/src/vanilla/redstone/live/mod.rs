//! The engine as the [`LiveBlocks`] of `orewyn:block-behaviour/api`: the running world calls
//! these hooks, and the engine acts on it through [`LevelHost`].

mod analog;
mod host;
mod noise;
mod sides;

use orewyn_shared::world::behaviour::{
    BlockLevel, Click, LiveBlocks, Pistons, Pos, Pushing, Side, Signals,
};
use orewyn_shared::world::{BlockPos, BlockRegistry};

use crate::vanilla::redstone::signal::Wires;
use crate::vanilla::redstone::{BlockId, Direction, Redstone, offset};
use analog::Analog;
use host::{LevelHost, block_pos, side_of};

/// What the engine needs to know of a state besides its properties.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shape {
    /// Carries power through itself (`isRedstoneConductor`).
    pub conductor: bool,
    /// Bit `6 * support + face`: faces as [`Direction::ALL`], supports full, rigid, centre.
    pub sturdy: u32,
    /// How a piston meets it.
    pub pushing: Pushing,
    /// Vanilla's ordinal of the instrument that a note block takes from it.
    pub instrument: u8,
}

/// `vanilla:redstone` in a running world.
#[derive(Debug)]
pub struct RedstoneLive {
    engine: Redstone,
    shapes: Vec<Shape>,
    analog: Vec<Analog>,
    pistons: Option<Pistons>,
    signals: Option<Signals>,
    /// The index of `sticky_piston` among the blocks of the registry.
    sticky: Option<BlockId>,
}

impl RedstoneLive {
    /// The engine for `registry`; `shape` answers for each state.
    #[must_use]
    pub fn new(registry: &BlockRegistry, shape: impl Fn(u32) -> Shape) -> Self {
        let count = u32::try_from(registry.state_count()).unwrap_or(u32::MAX);
        Self {
            engine: Redstone::new(registry),
            shapes: (0..count).map(shape).collect(),
            analog: (0..count).map(|s| Analog::of(registry, s)).collect(),
            pistons: None,
            signals: None,
            sticky: registry
                .block_names()
                .iter()
                .position(|n| n == "minecraft:sticky_piston")
                .and_then(|at| u32::try_from(at).ok())
                .map(BlockId),
        }
    }

    /// Pistons sound and clients play their block events.
    #[must_use]
    pub fn with_pistons(mut self, pistons: Option<Pistons>) -> Self {
        self.pistons = pistons;
        self
    }

    /// Note blocks, bells and copper bulbs sound and clients play their block events.
    #[must_use]
    pub fn with_signals(mut self, signals: Option<Signals>) -> Self {
        self.signals = signals;
        self
    }

    /// The strongest signal that a neighbour gives `pos` (`getBestNeighborSignal`).
    pub fn best_neighbor_signal(&self, level: &mut dyn BlockLevel, pos: Pos) -> u8 {
        self.engine
            .best_neighbor_signal(&self.host(level), block_pos(pos), Wires::Signal)
    }

    /// Whether `pos` is quasi-powered: it or the block above it has a signal.
    pub fn has_quasi_signal(&self, level: &mut dyn BlockLevel, pos: Pos) -> bool {
        self.engine
            .has_quasi_signal(&self.host(level), block_pos(pos))
    }

    fn host<'a>(&'a self, level: &'a mut dyn BlockLevel) -> LevelHost<'a> {
        LevelHost { level, live: self }
    }

    fn shape(&self, state: u32) -> Shape {
        self.shapes.get(state as usize).copied().unwrap_or_default()
    }

    fn analog(&self, state: u32) -> Analog {
        self.analog.get(state as usize).copied().unwrap_or_default()
    }

    /// The block of the state at `pos`; air outside the loaded world.
    fn block_at(&self, level: &dyn BlockLevel, pos: Pos) -> BlockId {
        self.engine
            .block_of(level.state(pos).unwrap_or(self.engine.air))
    }

    /// `updateNeighbourForOutputSignal`: tells the comparators that read `pos`.
    fn tell_comparators(&self, level: &mut dyn BlockLevel, pos: BlockPos, source: BlockId) {
        for dir in Direction::HORIZONTAL {
            let mut near = offset(pos, dir);
            let state = level.state(side_of(near)).unwrap_or(self.engine.air);
            if self.shape(state).conductor {
                near = offset(near, dir);
            }
            let at = side_of(near);
            if level
                .state(at)
                .is_some_and(|s| self.engine.is_comparator(s))
            {
                level.notify(at, source.0);
            }
        }
    }
}

impl LiveBlocks for RedstoneLive {
    fn acts(&self, state: u32) -> bool {
        self.engine.handles(state)
    }

    fn placement_state(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32) -> u32 {
        self.engine
            .placement_state(&self.host(level), block_pos(pos), state)
    }

    fn conducts(&self, state: u32) -> bool {
        self.shape(state).conductor
    }

    fn placed_by(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine.placed_by(&mut self.host(level), block_pos(pos));
    }

    fn placed(&self, level: &mut dyn BlockLevel, pos: Pos, old: u32) {
        self.engine
            .placed(&mut self.host(level), block_pos(pos), old);
    }

    fn removed(&self, level: &mut dyn BlockLevel, pos: Pos, old: u32, moved: bool) {
        self.engine
            .removed(&mut self.host(level), block_pos(pos), old, moved);
    }

    fn neighbour_changed(&self, level: &mut dyn BlockLevel, pos: Pos, block: u32) {
        self.engine
            .neighbor_changed(&mut self.host(level), block_pos(pos), BlockId(block));
    }

    fn update_shape(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32, side: Side) -> u32 {
        let dir = sides::direction(side);
        self.engine
            .update_shape(&mut self.host(level), block_pos(pos), state, dir)
    }

    fn indirect_shapes(&self, level: &mut dyn BlockLevel, pos: Pos, state: u32) {
        self.engine
            .indirect_shape_updates(&mut self.host(level), block_pos(pos), state);
    }

    fn tick(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine.tick(&mut self.host(level), block_pos(pos));
    }

    fn use_block(&self, level: &mut dyn BlockLevel, pos: Pos, click: Click) -> bool {
        let state = level.state(pos).unwrap_or(self.engine.air);
        // A head goes on top of a note block instead of tuning it.
        if click.head && click.face == Side::Up && self.engine.is_note_block(state) {
            return false;
        }
        let (host, at) = (&mut self.host(level), block_pos(pos));
        if self.engine.is_bell(state) {
            let face = sides::direction(click.face);
            return self.engine.hit_bell(host, at, face, click.height);
        }
        self.engine.use_block(host, at, sides::facing(click.yaw))
    }

    fn blown(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine.blown(&mut self.host(level), block_pos(pos));
    }

    fn attack(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine.attack(&mut self.host(level), block_pos(pos));
    }

    fn openers_changed(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine
            .openers_changed(&mut self.host(level), block_pos(pos));
    }

    fn block_event(&self, level: &mut dyn BlockLevel, pos: Pos, id: u8, param: u8) -> Option<u32> {
        let block = self.block_at(level, pos);
        let played =
            self.engine
                .block_event(&mut self.host(level), block_pos(pos), block, id, param);
        let sent = self.sent_block(level.state(pos)?, block)?;
        played.then_some(sent)
    }

    fn tick_moving(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine
            .tick_moving(&mut self.host(level), block_pos(pos));
    }

    fn touches(&self, state: u32) -> bool {
        self.engine.touches(state)
    }

    fn entity_inside(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine
            .entity_inside(&mut self.host(level), block_pos(pos));
    }

    fn step_on(&self, level: &mut dyn BlockLevel, pos: Pos) {
        self.engine.step_on(&mut self.host(level), block_pos(pos));
    }

    fn projectile_hit(
        &self,
        level: &mut dyn BlockLevel,
        pos: Pos,
        point: [f64; 3],
        arrow: bool,
    ) -> bool {
        self.engine
            .projectile_hit(&mut self.host(level), block_pos(pos), point, arrow)
    }

    fn will_destroy(&self, level: &mut dyn BlockLevel, pos: Pos, shears: bool, drops: bool) {
        let host = &mut self.host(level);
        self.engine
            .will_destroy(host, block_pos(pos), shears, drops);
    }

    fn gives_output(&self, state: u32) -> bool {
        self.analog(state).has()
    }

    fn output_changed(&self, level: &mut dyn BlockLevel, pos: Pos) {
        let source = self.block_at(level, pos);
        self.tell_comparators(level, block_pos(pos), source);
    }
}
