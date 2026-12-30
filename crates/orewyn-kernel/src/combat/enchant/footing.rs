//! What enchantments do when the wearer comes to another block: soul speed and frost
//! walker.

use std::path::Path;

use serde_json::Value;

use super::tools::{self, Effect};
use super::{Enchantment, EnchantmentValues, Linear};
use crate::kernel::combat::data::DataError;
use crate::model::AttributeModifier;

/// The parts of one enchantment's data that work by where its wearer is.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Footing {
    /// The attributes it changes on a soul block.
    on_soul: Vec<Effect>,
    /// The radius of the water it freezes, and the most that it can be.
    freezes: Option<(Linear, f32)>,
}

impl EnchantmentValues {
    /// What one enchantment on the boots changes while its wearer walks on a soul block.
    #[must_use]
    pub fn soul_modifiers(&self, on: Enchantment) -> Vec<(String, AttributeModifier)> {
        let effects = self.rest(on).map(|r| &r.footing.on_soul);
        let effects = effects.into_iter().flatten();
        effects.map(|e| e.on(on.level, "feet")).collect()
    }

    /// Whether one enchantment keeps magma and campfires from burning its wearer's feet.
    #[must_use]
    pub fn spares_stepping(&self, on: Enchantment) -> bool {
        self.rest(on).is_some_and(|r| r.spares_stepping)
    }

    /// Whether one enchantment changes anything on a soul block.
    #[must_use]
    pub fn works_on_soul(&self, on: Enchantment) -> bool {
        self.rest(on).is_some_and(|r| !r.footing.on_soul.is_empty())
    }

    /// The radius in blocks of the water that one enchantment freezes under its wearer.
    #[must_use]
    pub fn freeze_radius(&self, on: Enchantment) -> Option<f64> {
        let (radius, most) = self.rest(on)?.footing.freezes?;
        Some(f64::from(radius.at(on.level).clamp(0.0, most)))
    }
}

/// Reads them from the effects of one enchantment's file.
pub(super) fn parse(path: &Path, effects: &Value) -> Result<Footing, DataError> {
    let mut footing = Footing::default();
    let changed = effects["minecraft:location_changed"].as_array();
    for entry in changed.into_iter().flatten() {
        let effect = &entry["effect"];
        match effect["type"].as_str() {
            Some("minecraft:all_of") => {
                let all = effect["effects"].as_array().into_iter().flatten();
                for part in all.filter(|p| p["type"] == "minecraft:attribute") {
                    footing.on_soul.extend(tools::attribute(path, part)?);
                }
            }
            Some("minecraft:replace_disk") => {
                let radius = &effect["radius"];
                let most = tools::number(path, &radius["max"])?;
                let value = super::parse::linear(path, &radius["value"])?;
                footing.freezes = Some((value, most));
            }
            _ => {}
        }
    }
    Ok(footing)
}
