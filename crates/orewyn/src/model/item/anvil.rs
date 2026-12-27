//! What an anvil reads of a stack and what it writes to one: a seam, so that the kernel
//! reads no NBT.

use super::ItemStack;

/// What an anvil reads of the components of a stack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnvilFacts {
    /// The `repair_cost` component: the levels that earlier anvil work adds.
    pub repair_cost: u32,
    /// The plain text of the `custom_name` component.
    pub name: Option<String>,
    /// The enchantments by ID with their levels: the stored ones of an enchanted book.
    pub enchantments: Vec<(String, i32)>,
    /// The `unbreakable` component.
    pub unbreakable: bool,
}

/// What an anvil changes of a stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reforge {
    /// The `damage` component.
    pub damage: u32,
    /// The `repair_cost` component.
    pub repair_cost: u32,
    /// The enchantments, which replace the old ones.
    pub enchantments: Vec<(String, i32)>,
    /// What happens to the custom name.
    pub name: Rename,
}

/// A change of the custom name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Rename {
    /// The name stays.
    #[default]
    Keep,
    /// The custom name goes.
    Clear,
    /// A new custom name.
    Set(String),
}

/// What the two inputs of an anvil make.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Forged {
    /// The result; `None` when nothing comes of it or it costs too much.
    pub result: Option<ItemStack>,
    /// The levels that the screen shows.
    pub cost: u32,
    /// How many items of the second input a repair with material uses up; 0 for another use.
    pub materials: u8,
    /// Whether the second input stays when no material is used: only the name changes, or a
    /// plugin keeps it.
    pub only_rename: bool,
}

/// Reads and writes what an anvil works on.
pub trait AnvilFormat {
    /// The facts of a stack.
    fn anvil_facts(&self, stack: &ItemStack) -> AnvilFacts;

    /// `stack` with the changes; `None` if it would keep too much component data.
    fn reforged(&self, stack: &ItemStack, change: &Reforge) -> Option<ItemStack>;
}
