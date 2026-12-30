//! Which entities reach into the blocks that entities matter to, such as pressure plates and
//! tripwires. The blocks hear of them after the entities moved; the block ticks look again before
//! they run, as vanilla's ask where entities are then.
//!
//! `ponytail:` players, mobs, item entities, experience orbs, minecarts, falling blocks and arrows
//! only, each where it is at the end of the tick and not along its path. Mobs have the size of an
//! adult. Upgrade path: the entity sizes and movement of the entity framework (milestone 0.3.0).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::toucher::Toucher;
use super::write::Editor;
use crate::kernel::acts::STEP;
use crate::kernel::drops::size_of;
use crate::kernel::entities::Entity;
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::inventory::blocked::sitting_cat;
use crate::kernel::minecart::{Cart, HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::model::GameMode;
use crate::model::item::ItemData;
use orewyn_contracts::BlockHook;

/// Half the width of a player.
const PLAYER: f64 = 0.3;
/// The width and height of a falling block.
const FALLING: f64 = 0.98;
/// What vanilla shrinks a box by before it looks for the blocks in it.
const DEFLATE: f64 = 1.0e-5;

/// The box of an entity with its feet at `at`.
fn toucher([x, y, z]: [f64; 3], half: f64, height: f64, living: bool, on_ground: bool) -> Toucher {
    Toucher {
        min: [x - half, y, z - half],
        max: [x + half, y + height, z + half],
        living,
        minecart: false,
        signal: None,
        arrow: false,
        on_ground,
    }
}

/// The box of a mob, or nothing for what is no mob and for a bat, which sets off no block.
fn mob_toucher(e: &Entity) -> Option<Toucher> {
    let name = e.kind.info()?.name;
    let (width, height) = mob_size(e).filter(|_| name != "bat")?;
    let half = width / 2.0;
    Some(toucher(e.position, half, height, true, e.on_ground))
}

/// The box of a minecart, with the signal of its slots.
fn cart_toucher(cart: &Cart, items: Option<&ItemData>) -> Toucher {
    Toucher {
        minecart: true,
        signal: cart.signal(items),
        ..toucher(cart.position, WIDTH / 2.0, HEIGHT, false, cart.on_ground)
    }
}

/// The blocks that a box reaches into.
fn blocks_in(min: [f64; 3], max: [f64; 3]) -> impl Iterator<Item = Pos> + use<> {
    let [x0, y0, z0] = block_of(min.map(|v| v + DEFLATE));
    let [x1, y1, z1] = block_of(max.map(|v| v - DEFLATE));
    (x0..=x1).flat_map(move |x| (y0..=y1).flat_map(move |y| (z0..=z1).map(move |z| [x, y, z])))
}

impl Editor<'_> {
    /// Tells each block that an entity is in, in the order of their positions.
    pub(crate) fn entities_inside(&mut self) {
        let touched: Vec<Pos> = self.chunks.live.touching.keys().copied().collect();
        for pos in touched {
            if let Some(state) = self.chunks.state(pos) {
                let claimed = &mut self.chunks.ticks.claimed;
                if claimed.note(state, BlockHook::EntityContact, pos, None) {
                    continue;
                }
                self.live(state, |live, level| live.entity_inside(level, pos));
            }
        }
    }

    /// Notes the minecarts and `arrows` where they are now, in place of where they were. For
    /// a host with no players, which does not run `find_touching`.
    pub(crate) fn touch_moved(&mut self, arrows: impl Iterator<Item = Toucher>) {
        for list in self.chunks.live.touching.values_mut() {
            list.retain(|t| !t.minecart && !t.arrow);
        }
        self.chunks.live.touching.retain(|_, list| !list.is_empty());
        let carts = self.chunks.carts.iter();
        let items = self.chunks.live.items.as_deref();
        let moved: Vec<Toucher> = carts
            .map(|(_, c)| cart_toucher(c, items))
            .chain(arrows)
            .collect();
        for t in moved {
            for pos in blocks_in(t.min, t.max) {
                if self.chunks.state(pos).is_some_and(|s| self.touches(s)) {
                    self.chunks.live.touching.entry(pos).or_default().push(t);
                }
            }
        }
    }

    fn touches(&self, state: u32) -> bool {
        let live = self.chunks.behaviour(state).and_then(|p| p.live());
        let claimed = &self.chunks.ticks.claimed;
        claimed.owner(state, BlockHook::EntityContact).is_some()
            || live.is_some_and(|l| l.touches(state))
    }
}

impl State {
    /// The boxes of the entities of each world.
    fn touchers(&self) -> BTreeMap<&str, Vec<(Toucher, Option<EntityId>)>> {
        let mut all: BTreeMap<&str, Vec<(Toucher, Option<EntityId>)>> = BTreeMap::new();
        for &player in self.players.values() {
            let (Some(world), Some(p)) = (
                self.members.get(&player),
                self.activity.positions.get(&player),
            ) else {
                continue;
            };
            let mode = self.worlds.client_of(player).map(|c| c.mode);
            if mode == Some(GameMode::Spectator) || self.deaths.is_dead(player) {
                continue;
            }
            let height = self.player_height(player);
            let on_ground = self.bodies.get(&player).is_some_and(|b| b.on_ground);
            let found = toucher([p.x, p.y, p.z], PLAYER, height, true, on_ground);
            all.entry(world).or_default().push((found, Some(player)));
        }
        for e in self.entities.all.values() {
            if let Some(arrow) = e.shot.as_ref().and_then(|s| s.toucher())
                && self.simulates(e)
            {
                all.entry(e.world()).or_default().push((arrow, None));
            }
            if let Some(mob) = mob_toucher(e)
                && self.simulates(e)
            {
                all.entry(e.world()).or_default().push((mob, None));
            }
            let Some(loose) = &e.loose else { continue };
            // An entity that does not tick touches nothing.
            if !self.simulates(e) {
                continue;
            }
            let size = size_of(loose);
            let found = toucher(e.position, size / 2.0, size, false, e.on_ground);
            all.entry(e.world()).or_default().push((found, None));
        }
        for (world, chunks) in &self.chunks {
            all.entry(world)
                .or_default()
                .extend(chunks.carts.iter().filter_map(|(_, c)| {
                    let [x, _, z] = block_of(c.position);
                    self.activity.is_active(world, x, z).then_some(())?;
                    Some((cart_toucher(c, Some(&self.inventories.data)), None))
                }));
            let simulated = chunks.falls.iter().filter(|(_, f)| {
                let [x, _, z] = block_of(f.position);
                self.activity.is_active(world, x, z)
            });
            all.entry(world)
                .or_default()
                .extend(simulated.map(|(_, f)| {
                    let found = toucher(f.position, FALLING / 2.0, FALLING, false, false);
                    (found, None)
                }));
        }
        all
    }

    /// The blocks of each world that sitting cats reach into, whether or not they tick.
    fn cat_seats(&self) -> BTreeMap<String, BTreeSet<Pos>> {
        let mut seats = BTreeMap::<String, BTreeSet<Pos>>::new();
        for e in self.entities.all.values() {
            if let Some(body) = sitting_cat(e) {
                let cells = blocks_in(body.min.into(), body.max.into());
                seats.entry(e.world().to_owned()).or_default().extend(cells);
            }
        }
        seats
    }

    /// Notes which entities are in the blocks that they matter to, for the block ticks that
    /// ask.
    ///
    /// `ponytail:` on the tick thread: a world's boxes are too few to share, and gathering
    /// them is most of the step. Upgrade path: the boxes of all worlds in one batch.
    pub(crate) fn find_touching(&mut self) {
        let watched = self.watched(STEP);
        let mut found: BTreeMap<String, Vec<(Toucher, Option<EntityId>)>> = self
            .touchers()
            .into_iter()
            .map(|(world, t)| (world.to_owned(), t))
            .collect();
        let mut seats = self.cat_seats();
        for (world, chunks) in &mut self.chunks {
            chunks.live.touching.clear();
            chunks.live.cat_seats = seats.remove(world).unwrap_or_default();
            // A world without blocks that act has nothing to touch.
            if chunks.ticks.claimed.active.is_empty()
                && chunks.providers.blocks.iter().all(|p| p.live().is_none())
            {
                continue;
            }
            let changed = self.blocks.changed.entry(world.clone()).or_default();
            let editor = Editor::new(chunks, changed);
            for (t, player) in found.remove(world).unwrap_or_default() {
                for pos in blocks_in(t.min, t.max) {
                    let state = editor.chunks.state(pos);
                    let Some(state) = state.filter(|s| editor.touches(*s)) else {
                        continue;
                    };
                    let registry = editor.chunks.registry();
                    let block = registry.and_then(|r| r.block_name(state));
                    let presses = match (player.filter(|_| watched), block) {
                        (Some(p), Some(block)) => self.acts.presses(p, pos, block, &t),
                        _ => true,
                    };
                    if presses {
                        editor.chunks.live.touching.entry(pos).or_default().push(t);
                    }
                }
            }
        }
        self.acts.stepped_off();
    }

    /// Finds the entities where they are now and tells the blocks that they are in.
    pub(crate) fn tick_contacts(&mut self) {
        self.find_steps();
        self.find_touching();
        for (world, chunks) in &mut self.chunks {
            if !chunks.live.touching.is_empty() {
                let changed = self.blocks.changed.entry(world.clone()).or_default();
                Editor::new(chunks, changed).entities_inside();
            }
        }
    }
}
