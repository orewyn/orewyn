//! The boxes of the entities that blocks are told of ([`super::contacts`]).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::Pos;

use super::contacts::blocks_in;
use super::sweeps::Mover;
use super::toucher::Toucher;
use crate::kernel::drops::size_of;
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::entities::{Entity, Role};
use crate::kernel::inventory::blocked::sitting_cat;
use crate::kernel::minecart::{Cart, HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;
use crate::model::GameMode;
use crate::model::item::ItemData;

/// Half the width of a player.
const PLAYER: f64 = 0.3;
/// The width and height of a falling block.
const FALLING: f64 = 0.98;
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
        back: [0.0; 3],
    }
}

/// The box of a mob, or nothing for what is no mob and for a bat, which sets off no block.
fn mob_toucher(e: &Entity) -> Option<Toucher> {
    let name = e.kind.info()?.name;
    let (width, height) = mob_size(e).filter(|_| name != "bat")?;
    let half = width / 2.0;
    Some(toucher(e.position, half, height, true, e.on_ground))
}

/// The box of a minecart, without the signal of its slots: see [`signalled`].
pub(super) fn cart_toucher(cart: &Cart) -> Toucher {
    Toucher {
        minecart: true,
        ..toucher(cart.position, WIDTH / 2.0, HEIGHT, false, cart.on_ground)
    }
}

/// `t` with the signal of the slots of `cart`. Reading them decodes every stack, so it is done
/// only for a cart that is in a block that asks.
pub(super) fn signalled(t: Toucher, cart: &Cart, items: Option<&ItemData>) -> Toucher {
    Toucher {
        signal: cart.signal(items),
        ..t
    }
}

/// Whose box it is, as far as [`State::find_touching`] asks.
pub(super) enum Of {
    Player(EntityId),
    /// The number of a minecart, for its signal.
    Cart(u64),
    /// A mob, an item, an orb or an arrow.
    Entity(EntityId),
    /// A falling block of a world.
    Fall(u64),
}

impl Of {
    pub(super) const fn mover(&self) -> Mover {
        match *self {
            Self::Player(id) | Self::Entity(id) => Mover::Entity(id),
            Self::Cart(number) => Mover::Cart(number),
            Self::Fall(number) => Mover::Fall(number),
        }
    }
}

impl State {
    /// The boxes of the players, carts and falling blocks of each world, and of those of
    /// `entities` that are simulated.
    pub(super) fn touchers(&self, entities: &[EntityId]) -> BTreeMap<&str, Vec<(Toucher, Of)>> {
        let mut all: BTreeMap<&str, Vec<(Toucher, Of)>> = BTreeMap::new();
        for &player in self.players.values() {
            let (Some(world), Some(p)) = (
                self.members.get(&player),
                self.activity.positions.get(&player),
            ) else {
                continue;
            };
            let mode = self.worlds.with_row(player, |c| c.mode);
            if mode == Some(GameMode::Spectator) || self.deaths.is_dead(player) {
                continue;
            }
            let height = self.player_height(player);
            let on_ground = self.bodies.get(&player).is_some_and(|b| b.on_ground);
            let found = toucher([p.x, p.y, p.z], PLAYER, height, true, on_ground);
            all.entry(world)
                .or_default()
                .push((found, Of::Player(player)));
        }
        let listed = entities.iter();
        for (id, e) in listed.filter_map(|&id| Some((id, self.entities.all.get(&id)?))) {
            // An entity that does not tick touches nothing.
            if !self.simulates(e) {
                continue;
            }
            if let Some(arrow) = e.shot.as_ref().and_then(|s| s.toucher()) {
                all.entry(e.world())
                    .or_default()
                    .push((arrow, Of::Entity(id)));
            }
            if let Some(mob) = mob_toucher(e) {
                all.entry(e.world())
                    .or_default()
                    .push((mob, Of::Entity(id)));
            }
            let Some(loose) = &e.loose else { continue };
            let size = size_of(loose);
            let found = toucher(e.position, size / 2.0, size, false, e.on_ground);
            all.entry(e.world())
                .or_default()
                .push((found, Of::Entity(id)));
        }
        for (world, chunks) in &self.chunks {
            all.entry(world)
                .or_default()
                .extend(chunks.carts.iter().filter_map(|(number, c)| {
                    let [x, _, z] = block_of(c.position);
                    self.activity.is_active(world, x, z).then_some(())?;
                    Some((cart_toucher(c), Of::Cart(number)))
                }));
            let simulated = chunks.falls.iter().filter(|(_, f)| {
                let [x, _, z] = block_of(f.position);
                self.activity.is_active(world, x, z)
            });
            all.entry(world)
                .or_default()
                .extend(simulated.map(|(number, f)| {
                    let found = toucher(f.position, FALLING / 2.0, FALLING, false, false);
                    (found, Of::Fall(number))
                }));
        }
        all
    }

    /// The blocks of each world that sitting cats reach into, whether or not they tick.
    pub(super) fn cat_seats(&self) -> BTreeMap<String, BTreeSet<Pos>> {
        let mut seats = BTreeMap::<String, BTreeSet<Pos>>::new();
        let cats = self.entities.all.peek(Role::Seat).into_iter();
        for e in cats.filter_map(|id| self.entities.all.get(&id)) {
            if let Some(body) = sitting_cat(e) {
                let cells = blocks_in(body.min.into(), body.max.into());
                seats.entry(e.world().to_owned()).or_default().extend(cells);
            }
        }
        seats
    }
}
