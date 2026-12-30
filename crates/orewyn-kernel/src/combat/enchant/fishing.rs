//! What enchantments give a fishing rod.

use std::path::Path;

use serde_json::Value;

use super::{Enchantment, EnchantmentValues, Linear};
use crate::kernel::combat::data::DataError;

/// The parts of one enchantment's data about a catch.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Fishing {
    /// The seconds it takes from the wait for a bite.
    lure: Option<Linear>,
    /// What it adds to the luck of a catch.
    luck: Option<Linear>,
}

impl EnchantmentValues {
    /// The seconds that one enchantment takes from the wait for a bite.
    #[must_use]
    pub fn lure_seconds(&self, on: Enchantment) -> f32 {
        let lure = self.rest(on).and_then(|r| r.fishing.lure);
        lure.map_or(0.0, |l| l.at(on.level))
    }

    /// What one enchantment adds to the luck of a catch.
    #[must_use]
    pub fn fishing_luck(&self, on: Enchantment) -> f32 {
        let luck = self.rest(on).and_then(|r| r.fishing.luck);
        luck.map_or(0.0, |l| l.at(on.level))
    }
}

/// Reads them from the effects of one enchantment's file.
pub(super) fn parse(path: &Path, effects: &Value) -> Result<Fishing, DataError> {
    let value = |key: &str| -> Result<Option<Linear>, DataError> {
        let value = &effects[key][0]["effect"]["value"];
        let read = (!value.is_null()).then(|| super::parse::linear(path, value));
        read.transpose()
    };
    Ok(Fishing {
        lure: value("minecraft:fishing_time_reduction")?,
        luck: value("minecraft:fishing_luck_bonus")?,
    })
}
