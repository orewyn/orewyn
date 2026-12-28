//! One slot of a screen and what it takes.

use std::sync::Arc;

use crate::kernel::inventory::payment::PAYMENT_ITEMS;
use crate::model::item::{Equip, ItemStack, Recipes};

use super::is_one_of;

/// What a slot takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Rule {
    Any,
    /// Only takes: the output of a furnace.
    Output,
    /// The output of the crafting grid.
    Result,
    /// An armour slot.
    Wear(Equip),
    /// The fuel of a furnace.
    Fuel,
    /// A bottle slot of a brewing stand, which holds one.
    Bottle,
    /// The ingredient of a brewing stand.
    Reagent,
    /// The fuel of a brewing stand.
    BrewFuel,
    /// One of any item: what an enchanting table enchants.
    Single,
    /// One of what pays a beacon.
    Payment,
    /// An item that carries a map: the first slot of a cartography table.
    Mapped,
    /// A shulker box takes no shulker box.
    NoShulker,
    /// An input of a grindstone: an item that wears or is enchanted.
    Grindable,
    /// The banner, dye or pattern slot of a loom, by its number.
    Loom(u8),
    /// Only the items with these names, without `minecraft:`.
    Only(&'static [&'static str]),
    /// One of the items with these names, as `namespace:name`: what a plugin says.
    Named(Arc<[String]>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slot {
    pub stack: Option<ItemStack>,
    pub rule: Rule,
}

impl Slot {
    /// The most of `stack` that the slot takes; 0 for none.
    // complexity: 25, from before the limit (#1446)
    pub(crate) fn limit(&self, stack: &ItemStack, recipes: &Recipes) -> u8 {
        let max = stack.kind.max_stack;
        match &self.rule {
            Rule::Named(names) => u8::from(names.iter().any(|n| **n == *stack.kind.name)),
            Rule::Any => max,
            Rule::Single => 1,
            Rule::Bottle => u8::from(recipes.brewing.takes_input(stack.kind.id)),
            Rule::Reagent => {
                if recipes.brewing.takes_reagent(stack.kind.id) {
                    max
                } else {
                    0
                }
            }
            Rule::BrewFuel => {
                if stack.kind.brewing_uses > 0 {
                    max
                } else {
                    0
                }
            }
            Rule::Payment => u8::from(is_one_of(stack, &PAYMENT_ITEMS)),
            Rule::Output | Rule::Result => 0,
            Rule::Wear(at) => u8::from(stack.kind.equip == Some(*at)),
            Rule::Fuel => {
                if stack.kind.fuel > 0 {
                    max
                } else {
                    0
                }
            }
            Rule::Mapped => {
                if recipes.mapped(stack) {
                    max
                } else {
                    0
                }
            }
            Rule::Grindable => {
                let grinding = recipes.grinding.as_ref();
                if grinding.is_some_and(|g| g.takes(stack)) {
                    max
                } else {
                    0
                }
            }
            Rule::Loom(place) => {
                let weaving = recipes.weaving.as_ref();
                if weaving.is_some_and(|w| w.takes((*place).into(), stack)) {
                    max
                } else {
                    0
                }
            }
            Rule::NoShulker => {
                if stack.kind.name.ends_with("shulker_box") {
                    0
                } else {
                    max
                }
            }
            Rule::Only(names) => {
                if is_one_of(stack, names) {
                    max
                } else {
                    0
                }
            }
        }
    }
}
