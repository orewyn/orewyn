//! What an anvil makes, as the plugin that claims it says.

use super::ItemStack;

/// What the two inputs of an anvil make.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Forged {
    /// The result; `None` when nothing comes of it.
    pub result: Option<ItemStack>,
    /// The levels that the screen shows.
    pub cost: u32,
    /// How many items of the second input are used up.
    pub materials: u8,
    /// Whether the second input stays when no material is used.
    pub only_rename: bool,
}
