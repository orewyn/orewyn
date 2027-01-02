//! What an effect change event carries.

use crate::model::{EffectChange, EffectInstance};
use orewyn_contracts::contracts::Handle;

/// What an effect change event carries (`orewyn:player/effect-change`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectCall {
    /// Whose effects change.
    pub player: Handle,
    /// What is about to happen.
    pub change: EffectChange,
    /// The effect that a removal takes, as the player has it.
    pub had: Option<EffectInstance>,
    /// The entity type of who gives the effect, if the giver is named.
    pub source: Option<String>,
}
