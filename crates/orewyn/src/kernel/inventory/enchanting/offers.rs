//! What the three buttons of a table offer: by the rules, or as a plugin says.

use orewyn_shared::world::enchanting::{BUTTONS, Enchanting, Offer};

use super::super::layout::Open;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::plugin::BlockHook;

/// What one button does.
#[derive(Debug, Clone)]
pub(in crate::kernel::inventory) struct Button {
    /// The level that the player needs.
    pub needs: i32,
    /// The levels and the lapis lazuli that a press takes.
    pub levels: u32,
    pub lapis: u8,
    /// The enchantment that the button names, by number, with its level.
    pub clue: Option<(i32, i32)>,
    /// What the item becomes, when a plugin says; else the rules of the table say at the
    /// press.
    pub result: Option<ItemStack>,
}

impl State {
    /// What the table that `open` shows offers for `item`: what the plugin that claims it
    /// says, or else the rules, which offer nothing for an item that is enchanted already or
    /// that no table enchants.
    pub(super) fn offers(
        &mut self,
        open: &Open,
        player: EntityId,
        item: Option<&ItemStack>,
        seed: i32,
    ) -> [Option<Button>; BUTTONS] {
        let Some(item) = item else {
            return Default::default();
        };
        match self.station(&open.world, open.used, BlockHook::Enchant) {
            Some(owner) => self.claimed_offers(open, owner, player, item, seed),
            None => self.ruled(open, item, seed),
        }
    }

    fn ruled(&self, open: &Open, item: &ItemStack, seed: i32) -> [Option<Button>; BUTTONS] {
        let format = self.inventories.data.format.as_ref();
        if !self.cfg.parts.on(crate::plugin::Part::Crafting)
            || format.is_none_or(|f| f.enchanted(&item.components))
        {
            return Default::default();
        }
        let Some(book) = self.worlds.loot_book() else {
            return Default::default();
        };
        let on = Enchanting {
            item: &item.kind.name,
            seed,
            bookshelves: self.bookshelves(&open.world, open.used),
        };
        let offers = book.offers(on).unwrap_or_else(|e| {
            tracing::error!(exception.message = %e, "no enchantment offers");
            [Offer::default(); BUTTONS]
        });
        let mut price = 0;
        offers.map(|offer| {
            price += 1;
            (offer.cost > 0).then(|| Button {
                needs: offer.cost,
                levels: u32::from(price),
                lapis: price,
                clue: offer.clue,
                result: None,
            })
        })
    }
}
