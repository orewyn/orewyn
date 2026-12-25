//! The screens and slots of the minecarts that hold items.

use crate::kernel::item_flow::{Cause, Holder};
use crate::kernel::minecart::Cart;
use crate::kernel::minecart::Carts;
use orewyn_shared::world::loot::ContainerLoot;

use super::layout::Open;
use super::loot::fill;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ItemStack};

/// The number of the first container window; plugin menus use the numbers below.
pub(super) const FIRST_WINDOW: i32 = 101;

impl State {
    /// Opens the screen of the cart `cart` of the player's world.
    // ponytail: no `container-open` event, which names a block. Upgrade path: carts as
    // entities that plugins see.
    pub(crate) fn open_cart(&mut self, player: EntityId, cart: u64) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let held = self.chunks.get(&world).and_then(|c| c.carts.get(cart));
        let Some(kind) = held.and_then(Cart::holds) else {
            return;
        };
        self.close_screen(player, false);
        self.unpack_cart_loot(&world, cart);
        let inventory = self.inventory(player);
        inventory.windows = (inventory.windows + 1) % 100;
        inventory.open = Some(Open {
            window: FIRST_WINDOW + inventory.windows,
            world,
            used: [0; 3],
            kind,
            at: Vec::new(),
            cart: Some(cart),
            free: false,
            choice: None,
        });
        self.show_window(player);
    }

    /// `RandomizableContainer.unpackLootTable` for a cart, such as one of a mineshaft that a
    /// vanilla world saved.
    pub(crate) fn unpack_cart_loot(&mut self, world: &str, cart: u64) {
        let (Some(format), Some(book), Some(chunks)) = (
            self.inventories.data.format.clone(),
            self.worlds.loot_book(),
            self.chunks.get_mut(world),
        ) else {
            return;
        };
        let world_seed = chunks.seed();
        let Some(kind) = chunks.carts.get(cart).and_then(Cart::holds) else {
            return;
        };
        let Some((_, size)) = kind.entity() else {
            return;
        };
        let items = &self.inventories.data;
        let Some(held) = chunks.carts.get_mut(cart) else {
            return;
        };
        // The table stays if it cannot be rolled, so nothing is lost.
        let mut unfilled = held.clone();
        let Some((table, seed)) = unfilled.take_loot(items) else {
            return;
        };
        let mut data = unfilled.contents(items);
        let loot = ContainerLoot {
            world,
            world_seed,
            table: &table,
            seed,
        };
        if fill(&*book, &*format, &items.table, loot, size, &mut data).is_some() {
            *held = unfilled;
            chunks.set_cart_contents(cart, items, &data);
            let holder = Holder::Entity(Carts::uuid(world, cart));
            self.inventories.flow.note(holder, None, Cause::Loot);
        }
    }

    /// The slots of the cart that the screen shows; none for the screen of a block.
    pub(super) fn cart_slots(&self, open: &Open) -> Vec<Option<ItemStack>> {
        let Some(cart) = open.cart else {
            return Vec::new();
        };
        let held = self.chunks.get(&open.world).and_then(|c| c.carts.get(cart));
        let data = held.map_or_else(ContainerData::default, |c| {
            c.contents(&self.inventories.data)
        });
        let size = open.kind.entity().map_or(0, |e| usize::from(e.1));
        let mut slots = vec![None; size];
        for (at, stack) in data.items {
            if let Some(slot) = slots.get_mut(usize::from(at)) {
                *slot = Some(stack);
            }
        }
        slots
    }

    /// Writes the slots that a click of `player` changed into the cart.
    pub(super) fn set_cart_slots(
        &mut self,
        player: EntityId,
        open: &Open,
        changes: &[(usize, Option<ItemStack>)],
    ) {
        let Some(cart) = open.cart.filter(|_| !changes.is_empty()) else {
            return;
        };
        let mut slots = self.cart_slots(open);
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
            chunks.set_cart_contents(cart, &self.inventories.data, &data);
        }
        self.show_cart_viewers(&open.world, cart, Some(player));
    }

    /// Shows the players who look into the cart what it holds now.
    pub(crate) fn show_cart_viewers(&mut self, world: &str, cart: u64, except: Option<EntityId>) {
        let viewers: Vec<EntityId> = self
            .inventories
            .players
            .iter()
            .filter(|(player, i)| {
                Some(**player) != except
                    && i.open
                        .as_ref()
                        .is_some_and(|o| o.world == world && o.cart == Some(cart))
            })
            .map(|(player, _)| *player)
            .collect();
        for viewer in viewers {
            self.show_window(viewer);
        }
    }
}
