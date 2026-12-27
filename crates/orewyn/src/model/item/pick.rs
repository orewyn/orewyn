//! The pick key: what it gives for a block.

/// What the pick key gives for one block: as in vanilla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    /// The item, such as `minecraft:wheat_seeds` for wheat.
    pub item: String,
    /// The properties of the block state that the item keeps in its `block_state` component,
    /// each with the value that a plain item has.
    pub keeps: Vec<(String, String)>,
}
