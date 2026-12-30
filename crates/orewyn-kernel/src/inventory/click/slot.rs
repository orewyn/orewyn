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
    pub(crate) fn limit(&self, stack: &ItemStack, recipes: &Recipes) -> u8 {
        let max = stack.kind.max_stack;
        let id = stack.kind.id;
        // Whether the slot takes the item, and how many of it.
        let (takes, most) = match &self.rule {
            Rule::Named(names) => (names.iter().any(|n| **n == *stack.kind.name), 1),
            Rule::Any => (true, max),
            Rule::Single => (true, 1),
            Rule::Bottle => (recipes.brewing.takes_input(id), 1),
            Rule::Reagent => (recipes.brewing.takes_reagent(id), max),
            Rule::BrewFuel => (stack.kind.brewing_uses > 0, max),
            Rule::Payment => (is_one_of(stack, &PAYMENT_ITEMS), 1),
            Rule::Output | Rule::Result => (false, 0),
            Rule::Wear(at) => (stack.kind.equip == Some(*at), 1),
            Rule::Fuel => (stack.kind.fuel > 0, max),
            Rule::Mapped => (recipes.mapped(stack), max),
            Rule::Grindable => {
                let grinding = recipes.grinding.as_ref();
                (grinding.is_some_and(|g| g.takes(stack)), max)
            }
            Rule::Loom(place) => {
                let weaving = recipes.weaving.as_ref();
                let takes = weaving.is_some_and(|w| w.takes((*place).into(), stack));
                (takes, max)
            }
            Rule::NoShulker => (!stack.kind.name.ends_with("shulker_box"), max),
            Rule::Only(names) => (is_one_of(stack, names), max),
        };
        if takes { most } else { 0 }
    }
}
