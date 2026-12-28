//! Status effects: which there are, the active ones of an entity, and what a client
//! is told about them
//! ([ADR-0269](../../../docs/adr/ADR-0269-status-effects-are-synced-by-difference.md)).

use serde::{Deserialize, Serialize};

mod active;
mod kinds;
mod saved;

pub use active::{EffectChange, EffectInstance, Effects, INFINITE};
pub use kinds::Effect;

/// How a modifier changes the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operation {
    /// Adds the amount.
    AddValue,
    /// Adds that part of the base and what is added to it.
    AddMultipliedBase,
    /// Adds that part of everything before it.
    AddMultipliedTotal,
}

/// A modifier of an attribute, as `update_attributes` carries it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeModifier {
    /// Its ID; one without a namespace is in `minecraft`.
    pub id: String,
    /// What it adds, or the part of the total that it adds.
    pub amount: f64,
    /// How.
    pub operation: Operation,
}

/// An attribute with its base value and modifiers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeState {
    /// The attribute, without `minecraft:`.
    pub attribute: String,
    /// The value without modifiers.
    pub base: f64,
    /// What changes it.
    pub modifiers: Vec<AttributeModifier>,
}

impl AttributeState {
    /// The value with the modifiers, in vanilla's order of operations.
    #[must_use]
    pub fn total(&self) -> f64 {
        total(self.base, &self.modifiers)
    }
}

/// `base` with `modifiers`, in vanilla's order of operations.
pub(crate) fn total(base: f64, modifiers: &[AttributeModifier]) -> f64 {
    let of = |operation| {
        let all = modifiers.iter();
        all.filter(move |m| m.operation == operation)
            .map(|m| m.amount)
    };
    let added = base + of(Operation::AddValue).sum::<f64>();
    let based = added + added * of(Operation::AddMultipliedBase).sum::<f64>();
    of(Operation::AddMultipliedTotal).fold(based, |sum, m| sum * (1.0 + m))
}

/// What the edge tells a client about the effects of its own player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EffectCommand {
    /// An effect started or changed.
    Show(EffectInstance),
    /// An effect ended.
    Hide(Effect),
    /// The attributes that effects change.
    Attributes(Vec<AttributeState>),
    /// The yellow hearts.
    Absorption(f32),
}
