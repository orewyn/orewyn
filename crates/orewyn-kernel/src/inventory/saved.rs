//! What is saved of a player's inventory, and how it comes back.

use crate::kernel::inventory::Inventory;
use crate::model::SavedItems;
use crate::model::item::ItemStack;

impl Inventory {
    pub(super) fn saved(&self) -> SavedItems {
        let list = |slots: &[Option<ItemStack>], skip: usize| {
            slots
                .iter()
                .enumerate()
                .skip(skip)
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s.clone()?)))
                .collect()
        };
        SavedItems {
            // The first five slots are the crafting grid, which a leave empties.
            inventory: list(&self.own, 5),
            ender: list(&self.ender, 0),
            selected: self.selected,
        }
    }

    pub(crate) fn restore(&mut self, saved: &SavedItems) {
        for (slot, stack) in &saved.inventory {
            if let Some(s) = self.own.get_mut(usize::from(*slot)) {
                *s = Some(stack.clone());
            }
        }
        for (slot, stack) in &saved.ender {
            if let Some(s) = self.ender.get_mut(usize::from(*slot)) {
                *s = Some(stack.clone());
            }
        }
        self.selected = saved.selected.min(8);
    }
}
