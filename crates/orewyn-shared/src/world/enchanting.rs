//! What an enchanting table offers, as the kernel sees it. The vanilla providers
//! implement it.

use alloc::string::String;
use alloc::vec::Vec;

use super::loot::Refused;

/// The buttons of an enchanting table.
pub const BUTTONS: usize = 3;

/// One button of an enchanting table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Offer {
    /// The level that the player needs. The level is 0 for a button that offers nothing.
    pub cost: i32,
    /// The enchantment that the button names, as its number in the enchantment
    /// registry, with its level.
    pub clue: Option<(i32, i32)>,
}

/// What a table is asked about.
#[derive(Debug, Clone, Copy)]
pub struct Enchanting<'a> {
    /// The item on the table, such as `minecraft:iron_sword`.
    pub item: &'a str,
    /// The seed of the player.
    pub seed: i32,
    /// The bookshelves that reach the table.
    pub bookshelves: i32,
}

/// The rules of the enchanting table.
pub trait EnchantingTable {
    /// The three buttons for an item that has no enchantment yet. Every cost is 0
    /// for an item that a table cannot enchant.
    ///
    /// # Errors
    /// When the vanilla data cannot be read.
    fn offers(&self, on: Enchanting<'_>) -> Result<[Offer; BUTTONS], Refused>;

    /// What the button `button` with the cost `cost` puts on the item: each
    /// enchantment with its level.
    ///
    /// # Errors
    /// When the vanilla data cannot be read.
    fn chosen(
        &self,
        on: Enchanting<'_>,
        button: usize,
        cost: i32,
    ) -> Result<Vec<(String, i32)>, Refused>;

    /// The number of an enchantment in the enchantment registry, as in [`Offer::clue`].
    fn number(&self, enchantment: &str) -> Option<i32>;

    /// Whether the block gives the table next to it a bookshelf of power.
    fn gives_power(&self, block: &str) -> bool;

    /// Whether the block between a table and a bookshelf lets the power through.
    fn passes_power(&self, block: &str) -> bool;
}
