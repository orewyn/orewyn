//! Which entities reach into the blocks that entities matter to, such as pressure plates and
//! tripwires (`Entity.checkInsideBlocks`). The blocks hear of them after the entities moved; the
//! block ticks look again before they run, as vanilla's ask where entities are then.
//!
//! `ponytail:` players, item entities, experience orbs and falling blocks only, each where it
//! is at the end of the tick and not along its path. Entities that plugins spawn press nothing.
//! Upgrade path: the entity sizes and movement of the entity framework (milestone 0.3.0).

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{BlockView, Pos, TouchBox};

use super::write::Editor;
use crate::kernel::drops::size_of;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// An entity that reaches into a block.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Toucher {
    /// The corners of its box in the world.
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub living: bool,
}

impl Toucher {
    /// Whether it reaches into `area` of the block at `pos`; a touching face does not.
    pub(crate) fn reaches(&self, pos: Pos, area: TouchBox) -> bool {
        (0..3).all(|i| {
            let block = f64::from(pos[i]);
            self.min[i] < block + area.max[i] && self.max[i] > block + area.min[i]
        })
    }
}

/// Half the width of a player.
const PLAYER: f64 = 0.3;
/// The width and height of a falling block.
const FALLING: f64 = 0.98;
/// What vanilla shrinks a box by before it looks for the blocks in it.
const DEFLATE: f64 = 1.0e-5;

/// The box of an entity with its feet at `at`.
fn toucher([x, y, z]: [f64; 3], half: f64, height: f64, living: bool) -> Toucher {
    Toucher {
        min: [x - half, y, z - half],
        max: [x + half, y + height, z + half],
        living,
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// The blocks that a box reaches into.
fn blocks(t: &Toucher) -> impl Iterator<Item = Pos> + use<> {
    let [x0, y0, z0] = t.min.map(|v| floor(v + DEFLATE));
    let [x1, y1, z1] = t.max.map(|v| floor(v - DEFLATE));
    (x0..=x1).flat_map(move |x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| [x, y, z])))
}

impl Editor<'_> {
    /// Tells each block that an entity is in (`entityInside`), in the order of their positions.
    pub(crate) fn entities_inside(&mut self) {
        let touched: Vec<Pos> = self.chunks.live.touching.keys().copied().collect();
        for pos in touched {
            if let Some(state) = self.chunks.state(pos) {
                self.live(state, |live, level| live.entity_inside(level, pos));
            }
        }
    }

    fn touches(&self, state: u32) -> bool {
        let live = self.chunks.behaviour(state).and_then(|p| p.live());
        live.is_some_and(|l| l.touches(state))
    }
}

impl State {
    /// The boxes of the entities of each world.
    fn touchers(&self) -> BTreeMap<&str, Vec<Toucher>> {
        let mut all: BTreeMap<&str, Vec<Toucher>> = BTreeMap::new();
        for &player in self.players.values() {
            let (Some(world), Some(p)) =
                (self.members.get(&player), self.parts.positions.get(&player))
            else {
                continue;
            };
            let mode = self.worlds.client_of(player).map(|c| c.mode);
            if mode == Some(GameMode::Spectator) || self.deaths.is_dead(player) {
                continue;
            }
            let height = self.player_height(player);
            let found = toucher([p.x, p.y, p.z], PLAYER, height, true);
            all.entry(world).or_default().push(found);
        }
        for e in self.entities.all.values() {
            let Some(loose) = &e.loose else { continue };
            // An entity that does not tick touches nothing.
            if !self.simulates(e) {
                continue;
            }
            let size = size_of(loose);
            let found = toucher(e.position, size / 2.0, size, false);
            all.entry(&e.world).or_default().push(found);
        }
        for (world, chunks) in &self.chunks {
            let simulated = chunks.falls.iter().filter(|(_, f)| {
                let [x, _, z] = f.position.map(floor);
                self.parts.region_at(world, x, z).is_some()
            });
            all.entry(world)
                .or_default()
                .extend(simulated.map(|(_, f)| toucher(f.position, FALLING / 2.0, FALLING, false)));
        }
        all
    }

    /// Notes which entities are in the blocks that they matter to, for the block ticks that
    /// ask.
    pub(crate) fn find_touching(&mut self) {
        let mut found: BTreeMap<String, Vec<Toucher>> = self
            .touchers()
            .into_iter()
            .map(|(world, t)| (world.to_owned(), t))
            .collect();
        for (world, chunks) in &mut self.chunks {
            chunks.live.touching.clear();
            // A world without blocks that act has nothing to touch.
            if chunks.providers.blocks.iter().all(|p| p.live().is_none()) {
                continue;
            }
            let changed = self.blocks.changed.entry(world.clone()).or_default();
            let editor = Editor::new(chunks, changed);
            for t in found.remove(world).unwrap_or_default() {
                for pos in blocks(&t) {
                    let state = editor.chunks.state(pos);
                    if state.is_some_and(|s| editor.touches(s)) {
                        editor.chunks.live.touching.entry(pos).or_default().push(t);
                    }
                }
            }
        }
    }

    /// Finds the entities where they are now and tells the blocks that they are in.
    pub(crate) fn tick_contacts(&mut self) {
        self.find_touching();
        for (world, chunks) in &mut self.chunks {
            if !chunks.live.touching.is_empty() {
                let changed = self.blocks.changed.entry(world.clone()).or_default();
                Editor::new(chunks, changed).entities_inside();
            }
        }
    }
}
