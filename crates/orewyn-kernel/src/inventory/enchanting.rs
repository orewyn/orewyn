//! The enchanting table: what its three buttons offer, as the plugin that claims it says,
//! and what a press does.

use orewyn_shared::world::ticks::TickRandom;

use crate::model::GameMode;
use crate::model::item::{EnchantingScreen, ItemStack};

mod offers;

pub(super) use offers::Button;

use super::container::Kind;
use super::layout::Open;
use crate::kernel::acts::Intent;
use crate::kernel::events::wire::{ExperienceCause, PlayerAct};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

const ENCHANT: &str = "orewyn:player/enchant-item";

/// The table slot of the item to enchant. Slot 0 holds what a station makes.
pub(super) const ITEM: usize = 1;
/// The table slot of the lapis lazuli.
pub(super) const LAPIS: usize = 2;

impl State {
    /// The seed of the offers of a player, drawn when it has none yet.
    fn enchantment_seed(&mut self, player: EntityId) -> i32 {
        let tick = self.tick;
        let uuid = self.players.iter().find(|p| *p.1 == player);
        let (high, low) = uuid.map_or((0, 0), |p| p.0.as_u64_pair());
        let experience = &mut self.inventory(player).experience;
        if experience.enchantment_seed == 0 {
            experience.enchantment_seed = new_seed(&[tick, high, low]);
        }
        experience.enchantment_seed
    }

    /// The buttons of the screen of `player`, if it is an enchanting table.
    pub(super) fn enchanting_screen(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
    ) -> Option<EnchantingScreen> {
        let open = open.filter(|o| o.kind == Kind::Enchanting)?;
        let seed = self.enchantment_seed(player);
        let item = self.inventory(player).table[ITEM].clone();
        let offers = self.offers(open, player, item.as_ref(), seed);
        Some(EnchantingScreen {
            seed,
            offers: offers.map(|o| o.map_or((0, None), |o| (o.needs, o.clue))),
        })
    }

    /// A press of the button `button` of an enchanting table: the item gets what the
    /// button offers, for its lapis lazuli and levels. A
    /// creative player pays no lapis lazuli and needs no level.
    pub(super) fn enchant(&mut self, player: EntityId, open: &Open, button: i32) {
        let Ok(button) = usize::try_from(button) else {
            return;
        };
        let free = self.game_mode(player) == GameMode::Creative;
        let seed = self.enchantment_seed(player);
        let level = self.spendable_levels(player);
        let inventory = self.inventory(player);
        let item = inventory.table[ITEM].clone();
        let lapis = inventory.table[LAPIS].as_ref().map_or(0, |s| s.count);
        let offers = self.offers(open, player, item.as_ref(), seed);
        let offer = offers.into_iter().nth(button).flatten();
        let (Some(item), Some(offer)) = (item, offer) else {
            return;
        };
        let Ok(place) = u8::try_from(button) else {
            return;
        };
        let needed = u32::try_from(offer.needs).unwrap_or(u32::MAX);
        let cost = offer.levels;
        if !free && (lapis < offer.lapis || level < needed.max(cost)) {
            return;
        }
        if !self.watched(ENCHANT) {
            let _ = self.enchant_now(player, open, &item, button, cost);
        } else if !self.acts.waits(player, ENCHANT) {
            let act = PlayerAct::Enchant {
                block: open.used,
                item: item.kind.name.clone(),
                button: place,
                level: needed,
                cost,
            };
            let intent = Intent::Enchant {
                open: open.clone(),
                item,
            };
            self.acts.hold(player, act, intent);
        }
    }

    /// Enchants the item of the table, which must be `expected` still, for `cost` levels.
    pub(crate) fn enchant_now(
        &mut self,
        player: EntityId,
        open: &Open,
        expected: &ItemStack,
        button: usize,
        cost: u32,
    ) -> Result<(), &'static str> {
        if !self.has_open(player, open) {
            return Err("the table is closed");
        }
        let free = self.game_mode(player) == GameMode::Creative;
        let seed = self.enchantment_seed(player);
        let level = self.spendable_levels(player);
        let inventory = self.inventory(player);
        let item = inventory.table[ITEM].clone();
        let lapis = inventory.table[LAPIS].as_ref().map_or(0, |s| s.count);
        let offers = self.offers(open, player, item.as_ref(), seed);
        let offer = offers.into_iter().nth(button).flatten();
        item.filter(|i| i == expected).ok_or("the item is gone")?;
        let offer = offer.ok_or("there is no such offer")?;
        let needed = u32::try_from(offer.needs).unwrap_or(u32::MAX);
        if !free && (lapis < offer.lapis || level < needed.max(cost)) {
            return Err("the player cannot pay for it");
        }
        let done = offer.result;
        let enchanted = crate::kernel::advancements::item(&done);
        let next = new_seed(&[self.tick, u64::from(seed.cast_unsigned())]);
        let inventory = self.inventory(player);
        inventory.table[ITEM] = Some(done);
        if !free && let Some(stack) = &mut inventory.table[LAPIS] {
            stack.count = stack.count.saturating_sub(offer.lapis);
            if stack.count == 0 {
                inventory.table[LAPIS] = None;
            }
        }
        inventory.experience.enchantment_seed = next;
        if free {
            self.send_experience(player);
        } else {
            let paid = -i64::from(cost);
            self.change_experience(player, paid, true, ExperienceCause::Enchanting);
        }
        self.interacted(player, "enchant_item");
        self.deed(player, || crate::model::Deed::Enchanted {
            item: enchanted,
            levels: u8::try_from(cost).unwrap_or(u8::MAX),
        });
        self.show_window(player);
        Ok(())
    }
}

/// A new seed, never 0, which stands for none.
fn new_seed(of: &[u64]) -> i32 {
    #[expect(clippy::cast_possible_truncation, reason = "any 32 bits are a seed")]
    let seed = TickRandom::new(of).next_u64() as i32;
    if seed == 0 { 1 } else { seed }
}
