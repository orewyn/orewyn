//! The screens and slots of the vehicles that hold items: container carts and chest boats.

use orewyn_shared::world::loot::ContainerLoot;
use uuid::Uuid;

use super::container::Kind;
use super::layout::Open;
use super::loot::fill;
use crate::kernel::boat::{Boat, Boats};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::item_flow::{Cause, Holder};
use crate::kernel::minecart::{Cart, Carts};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ItemData, ItemStack};

/// The number of the first container window; plugin menus use the numbers below.
pub(super) const FIRST_WINDOW: i32 = 101;

/// The vehicle that a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holding {
    /// A container cart, by number.
    Cart(u64),
    /// A chest boat, by number.
    Boat(u64),
}

impl WorldChunks {
    /// What the slots of a vehicle hold.
    pub(crate) fn vehicle_contents(&self, held: Holding, items: &ItemData) -> ContainerData {
        let found = match held {
            Holding::Cart(n) => self.carts.get(n).map(|v| v.contents(items)),
            Holding::Boat(n) => self.boats.get(n).map(|v| v.contents(items)),
        };
        found.unwrap_or_default()
    }

    /// Keeps the new contents of a vehicle, so that the next save of its chunk has them.
    pub(crate) fn set_vehicle_contents(
        &mut self,
        held: Holding,
        items: &ItemData,
        data: &ContainerData,
    ) {
        match held {
            Holding::Cart(n) => self.set_cart_contents(n, items, data),
            Holding::Boat(n) => self.set_boat_contents(n, items, data),
        }
    }
}

impl State {
    /// The screen kind of a vehicle of `world` that holds items.
    fn vehicle_kind(&self, world: &str, held: Holding) -> Option<Kind> {
        let chunks = self.chunks.get(world)?;
        match held {
            Holding::Cart(n) => chunks.carts.get(n)?.holds(),
            Holding::Boat(n) => {
                let kind = chunks.boats.get(n)?.kind;
                kind.has_chest().then(|| Kind::Rows(kind.id()))
            }
        }
    }

    fn held_contents(&self, world: &str, held: Holding) -> ContainerData {
        let items = &self.inventories.data;
        let chunks = self.chunks.get(world);
        chunks.map_or_else(ContainerData::default, |c| c.vehicle_contents(held, items))
    }

    /// Opens the screen of a vehicle of the player's world.
    // ponytail: no `container-open` event, which names a block. Upgrade path: vehicles as
    // entities that plugins see.
    pub(crate) fn open_vehicle(&mut self, player: EntityId, held: Holding) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let Some(kind) = self.vehicle_kind(&world, held) else {
            return;
        };
        self.close_screen(player, false);
        self.unpack_vehicle_loot(&world, held);
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind,
            at: Vec::new(),
            vehicle: Some(held),
            free: false,
            claimed: false,
            choice: None,
        });
        self.show_window(player);
    }

    /// `RandomizableContainer.unpackLootTable` for a vehicle, such as a cart of a mineshaft
    /// that a vanilla world saved.
    pub(crate) fn unpack_vehicle_loot(&mut self, world: &str, held: Holding) {
        if !self.cfg.parts.on(crate::plugin::Part::Loot) {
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

    /// The slots of the vehicle that the screen shows; none for the screen of a block.
    pub(super) fn vehicle_slots(&self, open: &Open) -> Vec<Option<ItemStack>> {
        let Some(held) = open.vehicle else {
            return Vec::new();
        };
        let data = self.held_contents(&open.world, held);
        let size = open.kind.entity().map_or(0, |e| usize::from(e.1));
        let mut slots = vec![None; size];
        for (at, stack) in data.items {
            if let Some(slot) = slots.get_mut(usize::from(at)) {
                *slot = Some(stack);
            }
        }
        slots
    }

    /// Writes the slots that a click of `player` changed into the vehicle.
    pub(super) fn set_vehicle_slots(
        &mut self,
        player: EntityId,
        open: &Open,
        changes: &[(usize, Option<ItemStack>)],
    ) {
        let Some(held) = open.vehicle.filter(|_| !changes.is_empty()) else {
            return;
        };
        let mut slots = self.vehicle_slots(open);
        for (at, stack) in changes {
            if let Some(slot) = slots.get_mut(*at) {
                slot.clone_from(stack);
            }
        }
        let items = slots.into_iter().enumerate();
        let data = ContainerData {
            items: items
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s?)))
                .collect(),
            ..ContainerData::default()
        };
        if let Some(chunks) = self.chunks.get_mut(&open.world) {
            let items = &self.inventories.data;
            chunks.set_vehicle_contents(held, items, &data);
        }
        self.show_vehicle_viewers(&open.world, held, Some(player));
    }

    /// Shows the players who look into the vehicle what it holds now.
    pub(crate) fn show_vehicle_viewers(
        &mut self,
        world: &str,
        held: Holding,
        except: Option<EntityId>,
    ) {
        let viewers: Vec<EntityId> = self
            .inventories
            .players
            .iter()
            .filter(|(player, i)| {
                Some(**player) != except
                    && i.open
                        .as_ref()
                        .is_some_and(|o| o.world == world && o.vehicle == Some(held))
            })
            .map(|(player, _)| *player)
            .collect();
        for viewer in viewers {
            self.show_window(viewer);
        }
    }
}

/// A copy of a vehicle whose loot table is being rolled.
enum Unfilled {
    Cart(Cart),
    Boat(Boat),
}
