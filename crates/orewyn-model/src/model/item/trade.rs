//! The offers of a trade screen: vanilla's `MerchantOffer`.

use serde::{Deserialize, Serialize};

use super::ItemStack;
use crate::wire::{Nbt, NbtCompound};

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

#[cfg(test)]
mod tests;
