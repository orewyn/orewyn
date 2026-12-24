//! Status effects: which there are, the active ones of an entity, and what a client
//! is told about them
//! ([ADR i0199](../../../docs/adr/i0199-status-effects-are-synced-by-difference.md)).

use serde::{Deserialize, Serialize};

mod active;
mod kinds;

pub use active::{EffectInstance, Effects, INFINITE};
pub use kinds::Effect;

/// A modifier of an attribute, as `update_attributes` carries it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeModifier {
    /// Its ID, without `minecraft:`.
    pub id: String,
    /// What it adds, or the part of the total that it adds.
    pub amount: f64,
    /// `true` multiplies the total; `false` adds to the base.
    pub multiplies: bool,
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
