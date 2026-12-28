//! What eating does to the items: one goes, and a bowl, bottle or bucket comes back.

use crate::model::{EquipmentSlot, Hand};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::{HOTBAR, OFF_HAND};

/// The empty container that a food leaves behind.
fn remainder(item: &str) -> Option<&'static str> {
    match item.strip_prefix("minecraft:").unwrap_or(item) {
        "beetroot_soup" | "mushroom_stew" | "rabbit_stew" | "suspicious_stew" => Some("bowl"),
        "honey_bottle" | "potion" => Some("glass_bottle"),
        "milk_bucket" => Some("bucket"),
        // Fed to an axolotl, which keeps the fish only.
        "tropical_fish_bucket" => Some("water_bucket"),
        _ => None,
    }
}

impl State {
    /// The window slot and the item of a hand, if it holds one.
    pub(crate) fn in_hand(&self, player: EntityId, hand: Hand) -> Option<(usize, String)> {
        let inventory = self.inventories.players.get(&player)?;
        let (slot, shown) = match hand {
            Hand::Main => (
                HOTBAR + usize::from(inventory.selected),
                EquipmentSlot::MainHand,
            ),
            Hand::Off => (OFF_HAND, EquipmentSlot::OffHand),
        };
        Some((slot, inventory.shown(shown)?.kind.name.clone()))
    }

    /// Uses up one item of a slot that was eaten, and gives what it leaves behind.
    pub(crate) fn use_up(&mut self, player: EntityId, slot: usize, item: &str) {
        let left = remainder(item).and_then(|name| {
            let kind = self.inventories.data.table.get(name)?;
            crate::model::item::ItemStack::new(kind, 1)
        });
        if let Some(stack) = &left {
            self.made_flow(stack, crate::kernel::item_flow::Cause::Crafted);
        }
        let Some(held) = self.inventory(player).own.get_mut(slot) else {
            return;
        };
        super::click::split(held, 1);
        if let Some(stack) = left {
            if held.is_none() {
                *held = Some(stack);
            } else {
                self.store_or_drop(player, stack);
            }
        }
        self.show_window(player);
    }
}
