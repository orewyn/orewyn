//! What an anvil reads and writes of the components of a stack.

use crate::model::item::{AnvilFacts, AnvilFormat, ItemStack, Reforge, Rename};
use crate::wire::{Nbt, NbtCompound};

use super::{VanillaContainers, held, int};
use crate::storage::anvil::crafting::{components as stack_components, with as stack_with};

const REPAIR_COST: &str = "minecraft:repair_cost";

/// The component that holds the enchantments of a stack.
fn component(stack: &ItemStack) -> &'static str {
    if &*stack.kind.name == "minecraft:enchanted_book" {
        "minecraft:stored_enchantments"
    } else {
        "minecraft:enchantments"
    }
}

/// The plain text of a text component.
fn plain(text: &Nbt) -> String {
    match text {
        Nbt::String(s) => s.clone(),
        Nbt::List(list) => list.items().iter().map(plain).collect(),
        Nbt::Compound(c) => {
            let own = c.get("text").and_then(Nbt::as_str).unwrap_or_default();
            let extra = c.get("extra").map(plain).unwrap_or_default();
            format!("{own}{extra}")
        }
        _ => String::new(),
    }
}

impl AnvilFormat for VanillaContainers {
    fn anvil_facts(&self, stack: &ItemStack) -> AnvilFacts {
        let components = stack_components(stack);
        let levels = components.get(component(stack)).and_then(Nbt::as_compound);
        let enchantments = levels
            .into_iter()
            .flat_map(NbtCompound::iter)
            .filter_map(|(id, level)| Some((id.to_owned(), i32::try_from(int(Some(level))?).ok()?)))
            .collect();
        let cost = int(components.get(REPAIR_COST)).unwrap_or(0);
        AnvilFacts {
            repair_cost: u32::try_from(cost).unwrap_or(0),
            name: components.get(held::CUSTOM_NAME).map(plain),
            enchantments,
            unbreakable: components.get("minecraft:unbreakable").is_some(),
        }
    }

    fn reforged(&self, stack: &ItemStack, change: &Reforge) -> Option<ItemStack> {
        let mut components = stack_components(stack);
        components.remove("minecraft:damage");
        match i32::try_from(change.repair_cost).unwrap_or(i32::MAX) {
            0 => {
                components.remove(REPAIR_COST);
            }
            cost => {
                components.insert(REPAIR_COST, Nbt::Int(cost));
            }
        }
        if change.enchantments.is_empty() {
            components.remove(component(stack));
        } else {
            let mut levels = NbtCompound::new();
            for (id, level) in &change.enchantments {
                levels.insert(id.as_str(), Nbt::Int(*level));
            }
            components.insert(component(stack), Nbt::Compound(levels));
        }
        match &change.name {
            Rename::Set(name) => {
                components.insert(held::CUSTOM_NAME, Nbt::String(name.clone()));
            }
            Rename::Clear => {
                components.remove(held::CUSTOM_NAME);
            }
            Rename::Keep => {}
        }
        stack_with(&stack.kind, stack.count, change.damage, &components)
    }
}
