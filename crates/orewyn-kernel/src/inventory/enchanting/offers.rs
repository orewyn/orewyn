//! What the three buttons of a table offer, as a plugin says.

use orewyn_shared::world::enchanting::BUTTONS;

use super::super::layout::Open;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use orewyn_contracts::BlockHook;

/// What one button does.
#[derive(Debug, Clone)]
pub(in crate::inventory) struct Button {
    /// The level that the player needs.
    pub needs: i32,
    /// The levels and the lapis lazuli that a press takes.
    pub levels: u32,
    pub lapis: u8,
    /// The enchantment that the button names, by number, with its level.
    pub clue: Option<(i32, i32)>,
    /// What the item becomes.
    pub result: ItemStack,
}

impl State {
    /// What the table that `open` shows offers for `item`: what the plugin that claims it
    /// says. A table that no plugin claims offers nothing.
    pub(super) fn offers(
        &mut self,
        open: &Open,
        player: EntityId,
        item: Option<&ItemStack>,
        seed: i32,
    ) -> [Option<Button>; BUTTONS] {
        let owner = self.station(&open.world, open.used, BlockHook::Enchant);
        match (item, owner) {
            (Some(item), Some(owner)) => self.claimed_offers(open, owner, player, item, seed),
            _ => Default::default(),
        }
    }
}
