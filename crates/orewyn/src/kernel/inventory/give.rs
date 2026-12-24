//! Putting items into an inventory from outside: commands, broken containers, what a closed
//! screen leaves.

use crate::model::item::ItemStack;

use super::click::moves::fill;
use super::click::{Rule, Slot};
use super::{HOTBAR, OFF_HAND, OWN};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The main part and the hotbar, in the order that vanilla fills them.
pub(super) fn order() -> Vec<usize> {
    (HOTBAR..OFF_HAND).chain(9..HOTBAR).collect()
}

impl State {
    /// Puts a stack into the inventory. Returns what did not fit.
    pub(crate) fn store(&mut self, player: EntityId, stack: ItemStack) -> Option<ItemStack> {
        let inventory = self.inventory(player);
        let mut slots: Vec<Slot> = std::mem::take(&mut inventory.own)
            .into_iter()
            .map(|stack| Slot {
                stack,
                rule: Rule::Any,
            })
            .collect();
        let mut left = Some(stack);
        fill(&mut slots, &order(), &mut left);
        inventory.own = slots.into_iter().map(|s| s.stack).collect();
        debug_assert_eq!(inventory.own.len(), OWN);
        left
    }

    /// Puts a stack into the inventory where vanilla would also drop it on the ground.
    ///
    /// `ponytail:` what does not fit is deleted, with a warning. Upgrade path: items on the
    /// ground of 0.3.0.
    pub(crate) fn store_or_delete(&mut self, player: EntityId, stack: ItemStack) {
        if let Some(left) = self.store(player, stack) {
            tracing::warn!(
                player = %self.player_name(player),
                item = left.kind.name,
                count = left.count,
                "the inventory is full: the items are deleted"
            );
        }
    }

    /// Takes up to `most` items of an ID, or of every ID, from anywhere in the inventory.
    /// Returns how many went.
    pub(crate) fn take_items(&mut self, player: EntityId, item: Option<i32>, most: u32) -> u32 {
        let inventory = self.inventory(player);
        let mut taken = 0;
        let slots = inventory.own.iter_mut().skip(1);
        for slot in slots.chain([&mut inventory.cursor]) {
            let matches = slot
                .as_ref()
                .is_some_and(|s| item.is_none_or(|i| s.kind.id == i));
            if matches {
                let count = u8::try_from(most - taken).unwrap_or(u8::MAX);
                let got = super::click::split(slot, count);
                taken += got.map_or(0, |s| u32::from(s.count));
            }
        }
        taken
    }
}
