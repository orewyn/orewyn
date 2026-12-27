//! Beacons and conduits: the blocks that give effects to the players around them, ticked as in
//! vanilla.
//!
//! A world keeps the places of its sources (`LiveState::sources`), taken up when a block is
//! set or a chunk is loaded, so a tick costs what exists of them and not the world. A plugin
//! that claims one says what it gives to whom
//! ([ADR-0669](../../../../../docs/adr/ADR-0669-plugins-give-the-effects-of-beacons-and-conduits.md)).

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, NamedSound, SoundCategory};
use crate::plugin::{BlockHook, Part};

mod beacon;
mod claimed;
mod conduit;
pub(crate) mod powers;

/// Half the width of a player's box, and its height.
const HALF: f64 = 0.3;
const HEIGHT: f64 = 1.8;

/// Which of the two blocks a source is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Beacon,
    Conduit,
}

impl Source {
    fn of(block: &str) -> Option<Self> {
        match block {
            "minecraft:beacon" => Some(Self::Beacon),
            "minecraft:conduit" => Some(Self::Conduit),
            _ => None,
        }
    }
}

/// What a source was at its last look.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Lit {
    /// The layers of a beacon's pyramid, or the frame blocks of a conduit.
    size: u8,
}

/// The block entity type of the block named `block`, if it is a source.
pub(crate) fn entity_of(block: &str) -> Option<&'static str> {
    Source::of(block).map(|s| match s {
        Source::Beacon => "minecraft:beacon",
        Source::Conduit => "minecraft:conduit",
    })
}

impl State {
    /// Takes up the beacon or conduit at `pos` of a loaded chunk.
    pub(crate) fn wake_source(&mut self, world: &str, pos: Pos) {
        if self.source_at(world, pos).is_some()
            && let Some(chunks) = self.chunks.get_mut(world)
        {
            chunks.live.sources.entry(pos).or_default();
        }
    }

    fn source_at(&self, world: &str, pos: Pos) -> Option<Source> {
        let chunks = self.chunks.get(world)?;
        let name = chunks.registry()?.block_name(chunks.state(pos)?)?;
        Source::of(name)
    }

    /// One tick of the blocks that do something by themselves but hoppers, which tick later.
    pub(crate) fn tick_block_entities(&mut self) {
        self.tick_furnaces();
        self.tick_stands();
        self.tick_beacons();
        self.tick_gateways();
        self.tick_hives();
        self.tick_spawners();
        self.tick_game_tests();
    }

    /// One tick of every beacon and conduit that a player keeps active.
    fn tick_beacons(&mut self) {
        let all: Vec<(String, Pos, Lit)> = self
            .chunks
            .iter()
            .flat_map(|(world, c)| {
                let sources = c.live.sources.iter();
                sources.map(move |(&pos, &lit)| (world.clone(), pos, lit))
            })
            .collect();
        for (world, pos, lit) in all {
            let [x, _, z] = pos;
            let loaded = self
                .chunks
                .get(&world)
                .is_some_and(|c| c.full(ChunkPos::of_block(x, z)).is_some());
            let source = self.source_at(&world, pos);
            if source.is_none() {
                // A beacon that was broken says so; one whose chunk left says nothing, and
                // the load of the chunk takes it up again.
                if let Some(chunks) = self.chunks.get_mut(&world) {
                    chunks.live.sources.remove(&pos);
                }
                if loaded && lit.size > 0 {
                    self.source_sound(&world, pos, "beacon.deactivate");
                }
                continue;
            }
            if !self.activity.in_footprint(&world, x, z) {
                continue;
            }
            let size = match source {
                // The work of a beacon is that of a station.
                Some(Source::Beacon) if !self.beacon_works(&world, pos) => 0,
                Some(Source::Beacon) => self.tick_beacon(&world, pos, lit.size),
                _ => self.tick_conduit(&world, pos, lit.size),
            };
            if let Some(kept) = self
                .chunks
                .get_mut(&world)
                .and_then(|c| c.live.sources.get_mut(&pos))
            {
                kept.size = size;
            }
        }
    }

    /// Whether a beacon does anything: by vanilla's powers, or by the plugin that claims it.
    fn beacon_works(&self, world: &str, pos: Pos) -> bool {
        self.cfg.parts.on(Part::Crafting) || self.station(world, pos, BlockHook::Beacon).is_some()
    }

    /// The living players of a world, but spectators, whose box meets the box from `low` to
    /// `high`.
    pub(crate) fn players_in(&self, world: &str, low: [f64; 3], high: [f64; 3]) -> Vec<EntityId> {
        let players = self.players.values().copied();
        players
            .filter(|p| {
                let mode = self.worlds.client_of(*p).map(|c| c.mode);
                if self.members.get(p).is_none_or(|w| w != world)
                    || self.deaths.is_dead(*p)
                    || mode == Some(GameMode::Spectator)
                {
                    return false;
                }
                self.activity.positions.get(p).is_some_and(|at| {
                    let [x, y, z] = at.block();
                    let feet = [x - HALF, y, z - HALF];
                    let head = [x + HALF, y + HEIGHT, z + HALF];
                    (0..3).all(|i| feet[i] < high[i] && head[i] > low[i])
                })
            })
            .collect()
    }

    /// Plays `minecraft:block.<name>` from the middle of the block at `pos`.
    fn source_sound(&mut self, world: &str, pos: Pos, name: &str) {
        let sound = NamedSound {
            name: format!("minecraft:block.{name}"),
            category: SoundCategory::Block,
            volume: 1.0,
            pitch: 1.0,
            seed: self.tick.cast_signed(),
        };
        self.play_named(world, pos.map(|v| f64::from(v) + 0.5), &sound);
    }
}
