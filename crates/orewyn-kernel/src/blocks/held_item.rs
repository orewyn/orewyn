//! What a click reads of the held item, and the change that it makes to one of a stack.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{ItemEdit, ItemFacts};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Hand;
use crate::model::item::ItemStack;

impl State {
    /// What the components of the item in a hotbar slot say.
    pub(super) fn held_facts(&mut self, player: EntityId, hotbar: u8) -> ItemFacts {
        let format = self.inventories.data.format.clone();
        let held = self.inventory(player).hotbar(hotbar);
        let Some(held) = held else {
            return ItemFacts::default();
        };
        let facts = format.map(|format| format.facts(&held.components));
        ItemFacts {
            compost: held.kind.compost,
            ..facts.unwrap_or_default()
        }
    }

    /// Changes one item of a hotbar slot. The rest of a stack stays as it is.
    pub(crate) fn edit_one(&mut self, player: EntityId, hotbar: u8, edit: &ItemEdit) {
        let data = Arc::clone(&self.inventories.data);
        let Some(format) = &data.format else {
            return;
        };
        let Some(held) = self.inventory(player).hotbar(hotbar).cloned() else {
            return;
        };
        let kind = match edit {
            ItemEdit::WaterBottle => data.table.get("minecraft:potion"),
            ItemEdit::Lodestone(_) | ItemEdit::DebugProperty { .. } => Some(&held.kind),
        };
        let Some(mut one) = kind.and_then(|kind| ItemStack::new(kind, 1)) else {
            return;
        };
        one.damage = held.damage;
        one.components = format.edited(&held.components, edit).into();
        self.made_flow(&one, crate::kernel::item_flow::Cause::Crafted);
        if held.count > 1 {
            self.inventory(player).use_one(hotbar);
            self.store_or_drop(player, one);
        } else {
            self.inventory(player)
                .set_held(Hand::Main, hotbar, Some(one));
        }
    }
}
