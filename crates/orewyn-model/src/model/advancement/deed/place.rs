//! The blocks and places of a deed.

/// A block as advancements look at it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeedBlock {
    /// `minecraft:oak_door`.
    pub name: String,
    /// The properties of its state.
    pub state: Vec<(String, String)>,
}

/// A place: a position, its biome's ID and its dimension type.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Whereabouts {
    /// Where.
    pub position: [f64; 3],
    /// The ID in the biome registry, when the chunk is loaded.
    pub biome: Option<u32>,
    /// `minecraft:the_nether`.
    pub dimension: String,
    /// The structures with a piece here, of those that have been read.
    pub structures: Vec<String>,
}
