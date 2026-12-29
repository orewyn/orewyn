//! What an item adds to the attributes of whoever holds or wears it: its
//! `attribute_modifiers` component.

use crate::model::AttributeModifier;

/// One entry of the component.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemModifier {
    /// The attribute, without `minecraft:`.
    pub attribute: String,
    /// The slot group in which it works, such as `mainhand`, `armor` or `any`.
    pub slot: String,
    /// What it adds, its ID without `minecraft:`.
    pub modifier: AttributeModifier,
}
