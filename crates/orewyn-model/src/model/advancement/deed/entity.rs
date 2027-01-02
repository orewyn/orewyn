//! An entity that a deed is about.

use super::{DeedItem, Whereabouts};

/// An entity as advancements look at it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DeedEntity {
    /// Its type, such as `minecraft:cat`.
    pub kind: String,
    /// Where it is.
    pub at: Whereabouts,
    /// Whether it is a baby.
    pub baby: bool,
    /// The stacks in the main hand, off hand, head, chest, legs and feet, and on the body
    /// of an animal.
    pub equipment: [Option<DeedItem>; 7],
    /// The variant that it was given, such as `minecraft:tabby`.
    pub variant: Option<String>,
}
