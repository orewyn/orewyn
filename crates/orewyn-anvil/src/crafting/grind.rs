//! What a grindstone takes, as a client has it.

use crate::model::item::{Grinding, ItemStack};
use crate::wire::Nbt;

use super::stack::components;

const ENCHANTMENTS: &str = "minecraft:enchantments";
const STORED: &str = "minecraft:stored_enchantments";

/// The component that holds the enchantments of a stack.
fn held_in(stack: &ItemStack) -> &'static str {
    if stack.kind.name == "minecraft:enchanted_book" {
        STORED
    } else {
        ENCHANTMENTS
    }
}

/// The slots of a grindstone: they take what wears or is enchanted.
#[derive(Debug)]
pub struct Grind;

impl Grinding for Grind {
    fn takes(&self, stack: &ItemStack) -> bool {
        let components = components(stack);
        let levels = components.get(held_in(stack)).and_then(Nbt::as_compound);
        let enchanted = levels.is_some_and(|l| l.iter().next().is_some());
        enchanted || stack.kind.max_damage > 0 && components.get("minecraft:unbreakable").is_none()
    }
}
