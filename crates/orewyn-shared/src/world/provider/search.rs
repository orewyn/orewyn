//! What a search for a structure or a biome asks and answers.

use crate::world::BlockPos;
use crate::world::prelude::*;

/// What a search looks for: an ID (`namespace:name`), or a tag written with `#`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sought<'a> {
    /// A structure.
    Structure(&'a str),
    /// A biome.
    Biome(&'a str),
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The ID of the structure or biome, which a tag does not say.
    pub id: String,
    /// Where it is.
    pub at: BlockPos,
}
