//! The enchanting table and the numbers of the enchantments, as the kernel sees them. The
//! vanilla providers implement it.

/// The buttons of an enchanting table.
pub const BUTTONS: usize = 3;

/// The enchantment registry.
pub trait EnchantingTable {
    /// The number of an enchantment in the enchantment registry, which a button of an
    /// enchanting table names it by.
    fn number(&self, enchantment: &str) -> Option<i32>;
}
