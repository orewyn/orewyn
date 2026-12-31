//! How an anvil wears down.

/// The anvil that the anvil `block` wears down to. `None` is for a damaged one, which breaks.
#[must_use]
pub fn worn(block: &str) -> Option<&'static str> {
    match block {
        "minecraft:anvil" => Some("minecraft:chipped_anvil"),
        "minecraft:chipped_anvil" => Some("minecraft:damaged_anvil"),
        _ => None,
    }
}
