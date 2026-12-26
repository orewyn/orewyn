//! The enchanting table: what its three buttons offer, and what a press does. The rules
//! and their data are behind [`EnchantingTable`](orewyn_shared::world::enchanting).

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::enchanting::{BUTTONS, Enchanting, Offer};
use orewyn_shared::world::ticks::TickRandom;

use crate::model::GameMode;
use crate::model::item::{EnchantingScreen, ItemStack};
use crate::model::statistics::StatType;
use crate::plugin::BlockHook;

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

/// What one button does.
#[derive(Debug, Clone)]
pub(super) struct Button {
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
    /// The bookshelves that reach the table at `pos`: two blocks out and up to one up,
    /// with room between them and the table.
    fn bookshelves(&self, world: &str, pos: Pos) -> i32 {
        let (Some(book), Some(chunks)) = (self.worlds.loot_book(), self.chunks.get(world)) else {
            return 0;
        };
        let Some(registry) = chunks.registry() else {
            return 0;
        };
        let name = |[dx, dy, dz]: [i32; 3]| {
            let at = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
            chunks.state(at).and_then(|s| registry.block_name(s))
        };
        let mut count = 0;
        for x in -2..=2_i32 {
            for z in -2..=2_i32 {
                if x.abs() != 2 && z.abs() != 2 {
                    continue;
                }
                for y in 0..=1 {
                    let gives = name([x, y, z]).is_some_and(|b| book.gives_power(b));
                    let passes = name([x / 2, y, z / 2]).is_some_and(|b| book.passes_power(b));
                    count += i32::from(gives && passes);
                }
            }
        }
        count
    }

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

    /// What the table that `open` shows offers for `item`: what the plugin that claims it
    /// says, or else the rules, which offer nothing for an item that is enchanted already or
    /// that no table enchants.
    fn offers(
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
    /// button offers, for its lapis lazuli and levels (one to three by the rules). A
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
        let item = item.filter(|i| i == expected).ok_or("the item is gone")?;
        let offer = offer.ok_or("there is no such offer")?;
        let needed = u32::try_from(offer.needs).unwrap_or(u32::MAX);
        if !free && (lapis < offer.lapis || level < needed.max(cost)) {
            return Err("the player cannot pay for it");
        }
        let done = offer
            .result
            .or_else(|| self.enchanted_stack(open, &item, seed, button, offer.needs))
            .ok_or("nothing to enchant it with")?;
        let enchanted = crate::model::DeedItem {
            name: done.kind.name.clone(),
            count: done.count,
        };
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
        self.count(player, StatType::Custom, "minecraft:enchant_item", 1);
        self.deed(player, || crate::model::Deed::Enchanted {
            item: enchanted,
            levels: u8::try_from(cost).unwrap_or(u8::MAX),
        });
        self.show_window(player);
        Ok(())
    }

    /// `item` with what the button puts on it; a book becomes an enchanted book.
    fn enchanted_stack(
        &self,
        open: &Open,
        item: &ItemStack,
        seed: i32,
        button: usize,
        cost: i32,
    ) -> Option<ItemStack> {
        let on = Enchanting {
            item: &item.kind.name,
            seed,
            bookshelves: self.bookshelves(&open.world, open.used),
        };
        let chosen = self.worlds.loot_book()?.chosen(on, button, cost).ok()?;
        if chosen.is_empty() {
            return None;
        }
        let data = &self.inventories.data;
        data.format.as_ref()?.enchant(&data.table, item, &chosen)
    }
}

/// A new seed, never 0, which stands for none.
fn new_seed(of: &[u64]) -> i32 {
    #[expect(clippy::cast_possible_truncation, reason = "any 32 bits are a seed")]
    let seed = TickRandom::new(of).next_u64() as i32;
    if seed == 0 { 1 } else { seed }
}
