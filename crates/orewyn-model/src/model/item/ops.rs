//! What plugins read and change of inventories and containers (`host:inventory`).

use super::ItemStack;

/// Slots with what they get; `None` empties one.
pub type SlotStacks = Vec<(u8, Option<ItemStack>)>;

/// A new content for one slot. It takes effect only while the slot still holds what the
/// plugin was shown, so a plugin that writes back what it read cannot duplicate an item that
/// a player has moved in between.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotWrite {
    /// The slot.
    pub slot: u8,
    /// What it gets; `None` empties it.
    pub stack: Option<ItemStack>,
    /// What the plugin was shown in it.
    pub seen: Option<ItemStack>,
}

/// What a player carries, as plugins read it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Carried {
    /// The slots of the player's window that hold something.
    pub slots: Vec<(u8, ItemStack)>,
    /// The hotbar slot in the hand, 0 to 8.
    pub selected: u8,
}

/// A change of what a player carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryOp {
    /// Sets slots of the player's window.
    Set(Vec<SlotWrite>),
    /// Puts stacks where there is room. With `true`, what is dropped for want of room
    /// belongs to the player.
    Give(Vec<ItemStack>, bool),
    /// Takes up to `count` of the item with the ID `item`.
    Take {
        /// The ID in the item registry.
        item: i32,
        /// The most to take.
        count: u32,
    },
    /// Empties the inventory, the cursor and the crafting grid.
    Clear,
    /// Holds another hotbar slot.
    Select(u8),
}
