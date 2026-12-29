//! The loot tables of the vehicles that hold items.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::loot::ContainerLoot;
use uuid::Uuid;

use super::container::Kind;
use super::explore::Explorer;
use super::loot::fill;
use super::vehicle::Holding;
use crate::kernel::boat::{Boat, Boats};
use crate::kernel::claims::ContainerChoice;
use crate::kernel::item_flow::{Cause, Holder};
use crate::kernel::minecart::{Cart, Carts};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vibrations::line::block_of;

impl State {
    /// Rolls the loot table of a vehicle, such as a cart of a mineshaft that a vanilla world
    /// saved. A plugin that claims the vehicle's loot says what fills it.
    pub(crate) fn unpack_vehicle_loot(
        &mut self,
        world: &str,
        held: Holding,
        opener: Option<EntityId>,
    ) {
        let Some(kind) = self.vehicle_kind(world, held) else {
            return;
        };
        let entity = match kind {
            Kind::Rows(entity) => entity,
            Kind::Hopper => "minecraft:hopper_minecart",
            _ => return,
        };
        let choice = match self.claims.vehicle_loot(entity) {
            Some(owner) => {
                let Some((pos, table, seed)) = self.vehicle_table(world, held) else {
                    return;
                };
                let at = (Some(entity), owner);
                let Some(choice) = self.ask_loot(world, pos, at, (table, seed), opener) else {
                    return;
                };
                Some(choice)
            }
            None if !self.cfg.parts.on(orewyn_contracts::Part::Loot) => return,
            None => None,
        };
        self.fill_vehicle(world, held, choice.as_ref(), opener);
    }

    /// Where a vehicle is, with the table and seed that it still has.
    fn vehicle_table(&self, world: &str, held: Holding) -> Option<(Pos, String, i64)> {
        let items = &self.inventories.data;
        let chunks = self.chunks.get(world)?;
        let (position, table) = match held {
            Holding::Cart(n) => {
                let mut cart = chunks.carts.get(n)?.clone();
                (cart.position, cart.take_loot(items))
            }
            Holding::Boat(n) => {
                let mut boat = chunks.boats.get(n)?.clone();
                (boat.position, boat.take_loot(items))
            }
            Holding::Mount(_) => return None,
        };
        let (table, seed) = table?;
        Some((block_of(position), table, seed))
    }

    /// Fills a vehicle with `choice`, or with its own table. Gives the table.
    pub(crate) fn fill_vehicle(
        &mut self,
        world: &str,
        held: Holding,
        choice: Option<&ContainerChoice>,
        opener: Option<EntityId>,
    ) -> Option<String> {
        let kind = self.vehicle_kind(world, held)?;
        let (_, size) = kind.entity()?;
        let position = match held {
            Holding::Cart(n) => self.chunks.get(world)?.carts.get(n)?.position,
            Holding::Boat(n) => self.chunks.get(world)?.boats.get(n)?.position,
            Holding::Mount(_) => return None,
        };
        let biome = self.biome_name(world, block_of(position));
        let maps = self.inventories.maps.as_ref();
        let explorer = Explorer::new(self.chunks.get(world)?, maps, block_of(position));
        let format = self.inventories.data.format.clone()?;
        let book = self.worlds.loot_book()?;
        let chunks = self.chunks.get_mut(world)?;
        let world_seed = chunks.seed();
        let items = &self.inventories.data;
        // The table stays if it cannot be rolled, so nothing is lost: it is taken from a copy.
        let (own, mut data, unfilled) = match held {
            Holding::Cart(n) => {
                let mut v = chunks.carts.get(n)?.clone();
                (v.take_loot(items), v.contents(items), Unfilled::Cart(v))
            }
            Holding::Boat(n) => {
                let mut v = chunks.boats.get(n)?.clone();
                (v.take_loot(items), v.contents(items), Unfilled::Boat(v))
            }
            Holding::Mount(_) => return None,
        };
        let used = match choice {
            Some(choice) => choice.clone(),
            None => own.map(|(table, seed)| ContainerChoice {
                table,
                seed,
                luck: 0.0,
            })?,
        };
        let loot = ContainerLoot {
            world,
            world_seed,
            table: &used.table,
            seed: used.seed,
            luck: used.luck,
            biome: biome.as_deref(),
            explorer: explorer.as_ref().map(Explorer::lend),
        };
        fill(&*book, &*format, &items.table, loot, size, &mut data)?;
        let vehicle = match (held, unfilled) {
            (Holding::Cart(n), Unfilled::Cart(v)) => {
                *chunks.carts.get_mut(n)? = v;
                chunks.set_cart_contents(n, items, &data);
                Carts::uuid(world, n)
            }
            (Holding::Boat(n), Unfilled::Boat(v)) => {
                *chunks.boats.get_mut(n)? = v;
                chunks.set_boat_contents(n, items, &data);
                Boats::uuid(world, n)
            }
            _ => return None,
        };
        self.note_loot(vehicle);
        self.generated_loot(opener, &used.table);
        Some(used.table)
    }

    /// Tells plugins that what a vehicle holds now came from its loot table.
    fn note_loot(&mut self, vehicle: Uuid) {
        let holder = Holder::Entity(vehicle);
        self.inventories.flow.note(holder, None, Cause::Loot);
    }
}

/// A copy of a vehicle whose loot table is being rolled.
enum Unfilled {
    Cart(Cart),
    Boat(Boat),
}
