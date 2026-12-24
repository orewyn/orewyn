//! Block events and moving blocks: what pistons keep in a world. A moving block is a block
//! entity of its chunk, saved as vanilla saves it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use orewyn_shared::world::behaviour::{BlockView, Effect, Moving, Pos, Side};
use orewyn_shared::world::tag::{Compound, Tag, binary};
use orewyn_shared::world::{BlockRegistry, ChunkPos};

use super::effects::Cue;
use super::write::Editor;
use crate::kernel::chunks::WorldChunks;

/// The type of the block entity of a moving block.
const PISTON: &str = "minecraft:piston";

/// A queued block event: where, the block that queued it, its number and its parameter.
type Event = (Pos, u32, u8, u8);

/// A moving block that goes on to `progress`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Push {
    pub pos: Pos,
    /// As it was before the step.
    pub moving: Moving,
    pub progress: f32,
}

#[derive(Debug, Default)]
pub(crate) struct PistonState {
    events: VecDeque<Event>,
    moving: BTreeMap<Pos, Moving>,
    /// The order in which moving blocks were added, which is the order of their ticks.
    order: Vec<Pos>,
    /// Whether the blocks of the world tick now.
    pub(crate) in_tick: bool,
}

impl PistonState {
    /// Vanilla keeps one of two equal events.
    pub(crate) fn queue(&mut self, event: Event) {
        if !self.events.contains(&event) {
            self.events.push_back(event);
        }
    }

    fn keep(&mut self, pos: Pos, moving: Moving) {
        if self.moving.insert(pos, moving).is_none() {
            self.order.push(pos);
        }
    }

    fn drop_at(&mut self, pos: Pos) -> bool {
        let found = self.moving.remove(&pos).is_some();
        if found {
            self.order.retain(|p| *p != pos);
        }
        found
    }
}

impl WorldChunks {
    pub(crate) fn moving(&self, pos: Pos) -> Option<Moving> {
        self.live.pistons.moving.get(&pos).copied()
    }

    pub(crate) fn set_moving(&mut self, pos: Pos, moving: Moving) {
        if let Some(registry) = self.registry_arc() {
            self.set_block_entity(pos, encode(&registry, &moving));
        }
        self.live.pistons.keep(pos, moving);
    }

    pub(crate) fn remove_moving(&mut self, pos: Pos) {
        if self.live.pistons.drop_at(pos) {
            self.remove_block_entity(pos);
        }
    }

    /// Forgets the moving block of a place whose block changed, which took its block entity.
    pub(crate) fn forget_moving(&mut self, pos: Pos) {
        self.live.pistons.drop_at(pos);
    }

    /// Takes up the moving blocks that a chunk that reached `full` was saved with.
    pub(crate) fn open_moving(&mut self, pos: ChunkPos) {
        let (Some(chunk), Some(registry)) = (self.full(pos), self.registry_arc()) else {
            return;
        };
        for (at, entity) in &chunk.block_entities {
            if let Some(moving) = decode(&registry, &entity.nbt) {
                self.live.pistons.keep([at.x, at.y, at.z], moving);
            }
        }
    }

    /// Drops the moving blocks of a chunk that left memory.
    pub(crate) fn close_moving(&mut self, chunk: ChunkPos) {
        let gone: Vec<Pos> = self
            .live
            .pistons
            .order
            .iter()
            .copied()
            .filter(|p| ChunkPos::of_block(p[0], p[2]) == chunk)
            .collect();
        for pos in gone {
            self.live.pistons.drop_at(pos);
        }
    }
}

fn encode(registry: &BlockRegistry, moving: &Moving) -> Vec<u8> {
    let mut state = Compound::new();
    if let (Some(name), Some(info)) = (
        registry.block_name(moving.state),
        registry.state(moving.state),
    ) {
        state.insert("Name".to_owned(), Tag::String(name.to_owned()));
        let properties: Compound = info
            .pairs()
            .map(|(k, v)| (k.to_owned(), Tag::String(v.to_owned())))
            .collect();
        if !properties.is_empty() {
            state.insert("Properties".to_owned(), Tag::Compound(properties));
        }
    }
    let facing = match moving.facing {
        Side::Down => 0,
        Side::Up => 1,
        Side::North => 2,
        Side::South => 3,
        Side::West => 4,
        Side::East => 5,
    };
    let flag = |v: bool| Tag::Byte(i8::from(v));
    binary::write(&Compound::from([
        ("id".to_owned(), Tag::String(PISTON.to_owned())),
        ("blockState".to_owned(), Tag::Compound(state)),
        ("facing".to_owned(), Tag::Int(facing)),
        ("progress".to_owned(), Tag::Float(moving.previous)),
        ("extending".to_owned(), flag(moving.extending)),
        ("source".to_owned(), flag(moving.source)),
    ]))
}

/// The moving block of a block entity, if it is one.
fn decode(registry: &BlockRegistry, nbt: &[u8]) -> Option<Moving> {
    let c = binary::read(nbt).ok()?;
    if c.get("id") != Some(&Tag::String(PISTON.to_owned())) {
        return None;
    }
    let text = |c: &Compound, key: &str| match c.get(key) {
        Some(Tag::String(s)) => Some(s.clone()),
        _ => None,
    };
    let Some(Tag::Compound(state)) = c.get("blockState") else {
        return None;
    };
    let properties: Vec<(&str, &str)> = match state.get("Properties") {
        Some(Tag::Compound(p)) => p
            .iter()
            .filter_map(|(k, v)| match v {
                Tag::String(v) => Some((k.as_str(), v.as_str())),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let block = registry.state_id(&text(state, "Name")?, &properties)?;
    let facing = match c.get("facing") {
        Some(Tag::Int(1)) => Side::Up,
        Some(Tag::Int(2)) => Side::North,
        Some(Tag::Int(3)) => Side::South,
        Some(Tag::Int(4)) => Side::West,
        Some(Tag::Int(5)) => Side::East,
        _ => Side::Down,
    };
    let flag = |key: &str| matches!(c.get(key), Some(Tag::Byte(b)) if *b != 0);
    let mut moving = Moving::new(block, facing, flag("extending"), flag("source"));
    if let Some(Tag::Float(progress)) = c.get("progress") {
        (moving.progress, moving.previous) = (*progress, *progress);
    }
    Some(moving)
}

impl Editor<'_> {
    /// Vanilla's `runBlockEvents`, for the chunks that tick. The others keep theirs.
    pub(crate) fn run_block_events(&mut self, active: &BTreeSet<ChunkPos>) {
        let mut later = VecDeque::new();
        while let Some(event) = self.chunks.live.pistons.events.pop_front() {
            let (pos, block, id, param) = event;
            if !active.contains(&ChunkPos::of_block(pos[0], pos[2])) {
                later.push_back(event);
                continue;
            }
            let Some(state) = self.chunks.state(pos) else {
                continue;
            };
            if self.chunks.block_of(state) != block {
                continue;
            }
            // Clients must see what came before the event before they play it.
            if self.changed.events.is_empty() {
                let before = std::mem::take(&mut self.changed.blocks);
                self.changed.before_events.extend(before);
            }
            let mut played = false;
            self.live(state, |live, level| {
                played = live.block_event(level, pos, id, param);
            });
            if played {
                let effect = Effect::Block {
                    action: id,
                    param,
                    block,
                };
                self.changed.events.push(Cue::new(pos, effect));
            }
        }
        self.chunks.live.pistons.events = later;
    }

    /// The ticks of the moving blocks, which run after those of the entities.
    pub(crate) fn tick_moving(&mut self, active: &BTreeSet<ChunkPos>) {
        for pos in self.chunks.live.pistons.order.clone() {
            if !active.contains(&ChunkPos::of_block(pos[0], pos[2])) {
                continue;
            }
            if let Some(state) = self.chunks.state(pos) {
                self.live(state, |live, level| live.tick_moving(level, pos));
            }
        }
    }
}
