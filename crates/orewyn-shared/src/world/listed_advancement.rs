//! One advancement of the tree, as a plugin reads it.

use alloc::string::String;
use alloc::vec::Vec;

/// One advancement of the tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListedAdvancement {
    /// Its ID, such as `minecraft:story/root`.
    pub id: String,
    /// The advancement above it, or `None` for the top of a tree.
    pub parent: Option<String>,
    /// The names of its criteria.
    pub criteria: Vec<String>,
}
