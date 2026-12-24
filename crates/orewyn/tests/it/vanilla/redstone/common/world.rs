//! The blocks, the queues and vanilla's `setBlock`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

use orewyn::vanilla::redstone::{
    BlockId, Direction, Flags, Redstone, TickPriority, TorchToggles, offset,
};
use orewyn_shared::world::{BlockPos, BlockRegistry};

use super::pistons::Pistons;
use super::store::Store;
use super::updater::Updater;
use super::{Fact, Facts};

/// The block registry of the extracted vanilla data.
pub fn registry() -> BlockRegistry {
    let data = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let path = data.join("26.4.1/reports/blocks.json");
    let report = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("run `cargo xtask extract-data`: {}: {e}", path.display()));
    BlockRegistry::from_report(&report).unwrap()
}

/// `name[key=value,...]` with the properties in order of name.
fn describe(registry: &BlockRegistry, state: u32) -> String {
    let name = registry.block_name(state).unwrap();
    let info = registry.state(state).unwrap();
    if info.properties.is_empty() {
        return name.to_owned();
    }
    let props: Vec<String> = info
        .properties
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    format!("{name}[{}]", props.join(","))
}

/// A scheduled tick: its time, priority and order of scheduling.
type Due = (u64, TickPriority, u64);

pub struct World {
    pub registry: Rc<BlockRegistry>,
    pub engine: Rc<Redstone>,
    /// The facts of each state, by ID.
    facts: Vec<Fact>,
    pub time: u64,
    pub(super) blocks: Store,
    pub(super) updater: Updater,
    pub(super) queue: BTreeMap<Due, (BlockPos, BlockId)>,
    pub(super) scheduled: BTreeSet<(BlockPos, BlockId)>,
    pub(super) running: BTreeSet<(BlockPos, BlockId)>,
    pub(super) order: u64,
    pub(super) toggles: TorchToggles,
    pub(super) comparators: BTreeMap<BlockPos, u8>,
    pub(super) entities: BTreeMap<BlockPos, u32>,
    pub(super) carts: BTreeSet<BlockPos>,
    pub(super) pistons: Pistons,
}

impl World {
    pub fn new(registry: Rc<BlockRegistry>, facts: &Facts) -> Self {
        let count = u32::try_from(registry.state_count()).unwrap();
        Self {
            engine: Rc::new(Redstone::new(&registry)),
            facts: (0..count)
                .map(|id| facts.get(&describe(&registry, id)))
                .collect(),
            registry,
            time: 0,
            blocks: Store::default(),
            updater: Updater::default(),
            queue: BTreeMap::new(),
            scheduled: BTreeSet::new(),
            running: BTreeSet::new(),
            order: 0,
            toggles: TorchToggles::default(),
            comparators: BTreeMap::new(),
            entities: BTreeMap::new(),
            carts: BTreeSet::new(),
            pistons: Pistons::default(),
        }
    }

    /// The state for `name[key=value,...]`: the default state with the given properties.
    pub fn parse(&self, text: &str) -> u32 {
        let (name, rest) = text.split_once('[').unwrap_or((text, "]"));
        let base = self.registry.state_id(name, &[]).expect("a known block");
        let mut props: BTreeMap<String, String> = self
            .registry
            .state(base)
            .unwrap()
            .pairs()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        for pair in rest.trim_end_matches(']').split(',') {
            if let Some((k, v)) = pair.split_once('=') {
                props.insert(k.to_owned(), v.to_owned());
            }
        }
        let want: Vec<(&str, &str)> = props.iter().map(|(k, v)| (&**k, &**v)).collect();
        self.registry.state_id(name, &want).expect("a known state")
    }

    pub fn describe(&self, state: u32) -> String {
        describe(&self.registry, state)
    }

    pub fn fact(&self, pos: BlockPos) -> Fact {
        self.fact_of(self.state_at(pos))
    }

    pub fn fact_of(&self, state: u32) -> Fact {
        self.facts[state as usize]
    }

    pub fn state_at(&self, pos: BlockPos) -> u32 {
        self.blocks.get(pos)
    }

    pub fn comparator_at(&self, pos: BlockPos) -> u8 {
        self.comparators.get(&pos).copied().unwrap_or(0)
    }

    pub fn entities(&mut self, pos: BlockPos, count: u32) {
        if count == 0 {
            self.carts.remove(&pos);
            self.entities.remove(&pos);
        } else {
            self.entities.insert(pos, count);
        }
    }

    pub fn cart(&mut self, pos: BlockPos) {
        self.carts.insert(pos);
    }

    /// Vanilla's `Level.setBlock`, with the hooks of `LevelChunk.setBlockState`.
    pub(super) fn write(&mut self, pos: BlockPos, state: u32, flags: Flags) {
        let old = self.state_at(pos);
        if old == state {
            return;
        }
        self.blocks.set(pos, state);
        let engine = Rc::clone(&self.engine);
        let changed = engine.block_of(old) != engine.block_of(state);
        if changed {
            self.comparators.remove(&pos);
            self.pistons.remove(pos);
            let moved = flags.has(Flags::MOVED);
            if moved || flags.has(Flags::NEIGHBORS) {
                engine.removed(self, pos, old, moved);
            }
        }
        if engine.block_of(self.state_at(pos)) != engine.block_of(state) {
            return;
        }
        engine.placed(self, pos, old);
        if self.state_at(pos) != state {
            return;
        }
        if flags.has(Flags::NEIGHBORS) {
            self.add_multi(pos, engine.block_of(old), None);
            if self.facts[state as usize].analog.is_some() {
                self.analog_update(pos, engine.block_of(state));
            }
        }
        if flags.has(Flags::KNOWN_SHAPE) {
            return;
        }
        engine.indirect_shape_updates(self, pos, old);
        for dir in Direction::SHAPE_ORDER {
            self.add_shape(offset(pos, dir), dir.opposite());
        }
        engine.indirect_shape_updates(self, pos, state);
    }

    /// `updateNeighbourForOutputSignal`: tells comparators that read `pos`.
    fn analog_update(&mut self, pos: BlockPos, source: BlockId) {
        for dir in Direction::HORIZONTAL {
            let mut near = offset(pos, dir);
            if self.fact(near).conductor {
                near = offset(near, dir);
            }
            let name = self.registry.block_name(self.state_at(near));
            if name == Some("minecraft:comparator") {
                self.add_simple(near, source);
            }
        }
    }

    /// Places a block as a player does.
    pub fn place(&mut self, pos: BlockPos, state: u32) {
        let engine = Rc::clone(&self.engine);
        let state = engine.placement_state(self, pos, state);
        self.write(pos, state, Flags::ALL);
        engine.placed_by(self, pos);
    }

    /// Sets a block with no placement step, as a command does.
    pub fn set(&mut self, pos: BlockPos, state: u32) {
        self.write(pos, state, Flags::ALL);
    }

    pub fn use_block(&mut self, pos: BlockPos) {
        let engine = Rc::clone(&self.engine);
        engine.use_block(self, pos, Direction::North);
    }

    /// One game tick: the time, then the due ticks, the block events, the entities and the
    /// moving blocks.
    pub fn step(&mut self) {
        self.time += 1;
        self.pistons.in_tick = true;
        let later = self
            .queue
            .split_off(&(self.time + 1, TickPriority::ExtremelyHigh, 0));
        let due = std::mem::replace(&mut self.queue, later);
        let mut due: Vec<_> = due.into_iter().collect();
        due.sort_by_key(|((_, priority, order), _)| (*priority, *order));
        self.running = due.iter().map(|(_, tick)| *tick).collect();
        let engine = Rc::clone(&self.engine);
        for (_, (pos, block)) in due {
            self.running.remove(&(pos, block));
            self.scheduled.remove(&(pos, block));
            if engine.block_of(self.state_at(pos)) == block {
                engine.tick(self, pos);
            }
        }
        self.run_block_events();
        let inside: BTreeSet<BlockPos> = self.entities.keys().chain(&self.carts).copied().collect();
        for pos in inside {
            engine.entity_inside(self, pos);
        }
        self.tick_moving();
        self.pistons.in_tick = false;
    }
}
