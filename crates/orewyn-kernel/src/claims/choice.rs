//! What a container is filled with, as the `loot` hook asks and answers it.

/// The table, seed and luck that a container is filled with.
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerChoice {
    /// The loot table.
    pub table: String,
    /// The loot seed.
    pub seed: i64,
    /// The looter's luck.
    pub luck: f32,
}
