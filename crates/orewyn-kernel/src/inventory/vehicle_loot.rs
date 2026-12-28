//! The loot tables of the vehicles that hold items.

use orewyn_shared::world::loot::ContainerLoot;
use uuid::Uuid;

use super::loot::fill;
use super::vehicle::Holding;
use crate::kernel::boat::{Boat, Boats};
use crate::kernel::item_flow::{Cause, Holder};
use crate::kernel::minecart::{Cart, Carts};
use crate::kernel::tick::State;

impl State {
    /// Rolls the loot table of a vehicle, such as a cart of a mineshaft that a vanilla world saved.
    pub(crate) fn unpack_vehicle_loot(&mut self, world: &str, held: Holding) {
        if !self.cfg.parts.on(orewyn_contracts::Part::Loot) {
            return;
        }
        let Some(kind) = self.vehicle_kind(world, held) else {
            return;
        };
        let (Some(format), Some(book), Some(chunks), Some((_, size))) = (
            self.inventories.data.format.clone(),
            self.worlds.loot_book(),
            self.chunks.get_mut(world),
            kind.entity(),
        ) else {
            return;
        };
        let world_seed = chunks.seed();
        let items = &self.inventories.data;
        // The table stays if it cannot be rolled, so nothing is lost: it is taken from a copy.
        let taken = match held {
            Holding::Cart(n) => chunks.carts.get(n).cloned().and_then(|mut v| {
                let table = v.take_loot(items)?;
                Some((table, v.contents(items), Unfilled::Cart(v)))
            }),
            Holding::Boat(n) => chunks.boats.get(n).cloned().and_then(|mut v| {
                let table = v.take_loot(items)?;
                Some((table, v.contents(items), Unfilled::Boat(v)))
            }),
            Holding::Mount(_) => None,
        };
        let Some(((table, seed), mut data, unfilled)) = taken else {
            return;
        };
        let loot = ContainerLoot {
            world,
            world_seed,
            table: &table,
            seed,
        };
        if fill(&*book, &*format, &items.table, loot, size, &mut data).is_none() {
            return;
        }
        match (held, unfilled) {
            (Holding::Cart(n), Unfilled::Cart(v)) => {
                if let Some(cart) = chunks.carts.get_mut(n) {
                    *cart = v;
                }
                chunks.set_cart_contents(n, items, &data);
                self.note_loot(Carts::uuid(world, n));
            }
            (Holding::Boat(n), Unfilled::Boat(v)) => {
                if let Some(boat) = chunks.boats.get_mut(n) {
                    *boat = v;
                }
                chunks.set_boat_contents(n, items, &data);
                self.note_loot(Boats::uuid(world, n));
            }
            _ => {}
        }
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
