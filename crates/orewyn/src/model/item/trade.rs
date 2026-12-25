//! The offers of villagers: vanilla's `MerchantOffer`, the trade sets of the data, and how a
//! mob's NBT keeps them ([ADR i1283](../../../../../docs/adr/i1283-villager-offers-stay-in-the-entity-nbt.md)).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ItemStack, ItemTable};
use crate::wire::{Nbt, NbtCompound};

/// The experience that a villager needs to leave each level, from level 1.
const NEXT_LEVEL_XP: [i32; 4] = [10, 70, 150, 250];

/// One offer of a merchant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    /// The first thing that is paid, before demand and the special price.
    pub cost: ItemStack,
    /// The second thing that is paid.
    pub cost_b: Option<ItemStack>,
    /// What is bought.
    pub result: ItemStack,
    /// How often it was taken since the last restock.
    pub uses: i32,
    /// After this many uses it is locked.
    pub max_uses: i32,
    /// Whether a trade drops experience orbs.
    pub reward_exp: bool,
    /// The experience of the villager for one trade.
    pub xp: i32,
    /// What gossip and the hero effect take off or add.
    pub special_price: i32,
    /// How strongly demand and reputation move the price.
    pub price_multiplier: f32,
    /// How sought after the offer was at the last restocks.
    pub demand: i32,
}

impl Offer {
    /// Whether it can not be taken again until a restock.
    #[must_use]
    pub fn out_of_stock(&self) -> bool {
        self.uses >= self.max_uses
    }

    /// How many of the first cost are paid now: demand raises it, the special price moves it.
    #[must_use]
    pub fn price(&self) -> u8 {
        let count = i32::from(self.cost.count);
        #[allow(clippy::cast_possible_truncation, reason = "floored, as vanilla does")]
        #[allow(clippy::cast_precision_loss, reason = "vanilla multiplies in floats")]
        let raised = (count.saturating_mul(self.demand) as f32 * self.price_multiplier).floor();
        #[allow(clippy::cast_possible_truncation, reason = "a whole number")]
        let price = count
            .saturating_add((raised as i32).max(0))
            .saturating_add(self.special_price);
        let top = i32::from(self.cost.kind.max_stack).max(1);
        u8::try_from(price.clamp(1, top)).unwrap_or(1)
    }

    /// Whether the two payment stacks cover the price.
    #[must_use]
    pub fn paid_by(&self, a: Option<&ItemStack>, b: Option<&ItemStack>) -> bool {
        let covers = |cost: &ItemStack, count: u8, paid: Option<&ItemStack>| {
            paid.is_some_and(|p| is_cost(cost, p) && p.count >= count)
        };
        covers(&self.cost, self.price(), a)
            && match &self.cost_b {
                Some(cost) => covers(cost, cost.count, b),
                None => b.is_none(),
            }
    }
}

/// Whether `paid` is what `cost` asks for: the item, with every component that the cost names.
#[must_use]
pub fn is_cost(cost: &ItemStack, paid: &ItemStack) -> bool {
    if cost.kind.id != paid.kind.id {
        return false;
    }
    if cost.components.is_empty() {
        return true;
    }
    let components = |s: &ItemStack| match s.to_nbt().get("components") {
        Some(Nbt::Compound(c)) => c.clone(),
        _ => NbtCompound::default(),
    };
    let have = components(paid);
    components(cost)
        .iter()
        .all(|(key, value)| have.get(key) == Some(value))
}

/// What a villager keeps of its trade.
#[derive(Debug, Clone, PartialEq)]
pub struct Merchant {
    /// Such as `minecraft:farmer`.
    pub profession: String,
    /// The village it comes from, such as `minecraft:plains`.
    pub villager_type: String,
    /// 1 to 5.
    pub level: u32,
    /// Its experience.
    pub xp: i32,
    /// Its offers; `None` until it was asked for them once.
    pub offers: Option<Vec<Offer>>,
}

impl Merchant {
    /// Whether it has a job that trades.
    #[must_use]
    pub fn trades(&self) -> bool {
        !matches!(
            self.profession.as_str(),
            "minecraft:none" | "minecraft:nitwit"
        )
    }

    /// Whether its experience takes it to the next level.
    #[must_use]
    pub fn levels_up(&self) -> bool {
        let next = self
            .level
            .checked_sub(1)
            .and_then(|i| NEXT_LEVEL_XP.get(usize::try_from(i).unwrap_or(usize::MAX)));
        next.is_some_and(|need| self.xp >= *need)
    }
}

/// An offer of the data that a villager may draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    /// The offer as a villager gets it.
    pub offer: Offer,
    /// The only villager type that offers it; `None` for every type.
    pub villager_type: Option<String>,
}

/// The offers that one profession draws from at one level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TradeSet {
    /// How many are drawn.
    pub amount: usize,
    /// What they are drawn from.
    pub trades: Vec<Trade>,
}

/// The trade sets of the data, by profession (such as `farmer`) and level.
#[derive(Debug, Clone, Default)]
pub struct TradeBook(pub BTreeMap<(String, u32), TradeSet>);

impl TradeBook {
    /// The offers that a villager of this job, type and level gets: `amount` of the set,
    /// none twice. `random(n)` draws a number below `n`.
    pub fn draw(&self, merchant: &Merchant, mut random: impl FnMut(usize) -> usize) -> Vec<Offer> {
        let job = merchant.profession.trim_start_matches("minecraft:");
        let Some(set) = self.0.get(&(job.to_owned(), merchant.level)) else {
            return Vec::new();
        };
        let mut left: Vec<&Trade> = set
            .trades
            .iter()
            .filter(|t| {
                t.villager_type
                    .as_deref()
                    .is_none_or(|v| v == merchant.villager_type)
            })
            .collect();
        let mut drawn = Vec::new();
        while drawn.len() < set.amount && !left.is_empty() {
            let at = random(left.len()).min(left.len() - 1);
            drawn.push(left.remove(at).offer.clone());
        }
        drawn
    }
}

/// Reads and writes the trade of a villager in its NBT.
pub trait TradeFormat {
    /// The trade of the villager whose network NBT `nbt` is. `None` when it says nothing of
    /// a profession, or holds an offer of an item that the table does not have, which then
    /// stays as it is.
    fn merchant(&self, table: &ItemTable, nbt: &[u8]) -> Option<Merchant>;

    /// `nbt` with the level, experience and offers of `merchant` written into it.
    fn with_merchant(&self, nbt: &[u8], merchant: &Merchant) -> Vec<u8>;
}

#[cfg(test)]
mod tests;
