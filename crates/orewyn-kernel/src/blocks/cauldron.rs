//! What a click on a cauldron does to the held item, and what vanilla counts of it.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Held, ItemEdit, ItemFacts, Pos};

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
            ItemEdit::Transmute(name) => data.table.get(name),
            ItemEdit::WaterBottle => data.table.get("minecraft:potion"),
            ItemEdit::Undye
            | ItemEdit::PopPattern
            | ItemEdit::Lodestone(_)
            | ItemEdit::DebugProperty { .. } => Some(&held.kind),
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

    /// Counts vanilla's statistic of a use of a cauldron.
    pub(super) fn count_cauldron(
        &mut self,
        player: EntityId,
        pos: Pos,
        item: Option<&str>,
        held: &Held,
    ) {
        let world = self.members.get(&player);
        let chunks = world.and_then(|w| self.chunks.get(w));
        let block = chunks.and_then(|c| c.registry()?.block_name(c.state(pos)?));
        if !block.is_some_and(|name| name.ends_with("cauldron")) {
            return;
        }
        let key = match (held, item) {
            (Held::Edited(ItemEdit::Undye), _) => "clean_armor",
            (Held::Edited(ItemEdit::PopPattern), _) => "clean_banner",
            (Held::Edited(ItemEdit::Transmute(_)), _) => "clean_shulker_box",
            (Held::Becomes(left), Some(item)) if left == "minecraft:bucket" && item != left => {
                "fill_cauldron"
            }
            _ => "use_cauldron",
        };
        self.interacted(player, key);
    }
}
