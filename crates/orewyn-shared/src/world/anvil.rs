//! What an anvil asks of the enchantments, as the kernel sees it. The vanilla providers
//! implement it.

/// What one enchantment means at an anvil, for one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnvilEnchantment {
    /// The highest level that combining reaches.
    pub max_level: i32,
    /// The levels that each of its levels costs.
    pub cost: i32,
    /// Whether the item takes it.
    pub supports: bool,
}

/// The rules of the enchantments at an anvil.
pub trait AnvilBook {
    /// The enchantment `id` on `item`. `None` is for an enchantment that the data does not have.
    fn anvil_enchantment(&self, item: &str, id: &str) -> Option<AnvilEnchantment>;

    /// Whether two different enchantments can be on one item.
    fn compatible(&self, a: &str, b: &str) -> bool;
}

/// The anvil that the anvil `block` wears down to. `None` is for a damaged one, which breaks.
#[must_use]
pub fn worn(block: &str) -> Option<&'static str> {
    match block {
        "minecraft:anvil" => Some("minecraft:chipped_anvil"),
        "minecraft:chipped_anvil" => Some("minecraft:damaged_anvil"),
        _ => None,
    }
}
