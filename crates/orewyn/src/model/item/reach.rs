//! What the components of an item say about how far its holder attacks.

use crate::model::AttributeModifier;

/// The `attack_range` of an item, which replaces the `entity_interaction_range` attribute.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttackRange {
    /// The nearest and the farthest that a player hits.
    pub survival: (f64, f64),
    /// The same in creative mode.
    pub creative: (f64, f64),
    /// What both ends give beyond that.
    pub margin: f64,
}

/// The parts of an item's components that a reach check reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemReach {
    /// The item's own range.
    pub attack_range: Option<AttackRange>,
    /// What it adds to `entity_interaction_range`, each with its slot group (`mainhand`,
    /// `armor`, `any` and so on).
    pub modifiers: Vec<(String, AttributeModifier)>,
}
