//! What enchantments do outside a fight: attributes, wear, repair and the curses.

use std::path::Path;

use serde_json::Value;

use super::footing::{self, Footing};
use super::{Enchantment, EnchantmentValues, Linear};
use crate::kernel::combat::data::{DataError, content};
use crate::model::{AttributeModifier, Operation};

/// How much an attribute effect adds, by level.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Amount {
    Linear(Linear),
    /// The level squared, plus this.
    Squared(f32),
}

/// One attribute effect. Names and IDs are without `minecraft:`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Effect {
    attribute: String,
    id: String,
    operation: Operation,
    amount: Amount,
}

impl Effect {
    /// The attribute and what a `level` of it in `slot` adds.
    pub(super) fn on(&self, level: u8, slot: &str) -> (String, AttributeModifier) {
        let amount = match self.amount {
            Amount::Linear(linear) => linear.at(level),
            Amount::Squared(added) => f32::from(level).powi(2) + added,
        };
        let modifier = AttributeModifier {
            id: format!("{}/{slot}", self.id),
            amount: amount.into(),
            operation: self.operation,
        };
        (self.attribute.clone(), modifier)
    }
}

/// The parts of one enchantment's data that are not about a fight.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Rest {
    /// The slots in which it works, as vanilla names their groups.
    slots: Vec<String>,
    attributes: Vec<Effect>,
    /// The chance that a point of wear of anything but armour is left out.
    spared: Option<(Linear, Linear)>,
    /// The durability that each experience point repairs.
    repair: Option<f32>,
    binds: bool,
    vanishes: bool,
    pub(super) footing: Footing,
}

impl EnchantmentValues {
    pub(super) fn rest(&self, on: Enchantment) -> Option<&Rest> {
        self.0.get(on.kind as usize).map(|e| &e.rest)
    }

    /// What one enchantment on the item in `slot` (`mainhand`, `head` and so on) changes:
    /// each attribute with its modifier.
    #[must_use]
    pub fn modifiers(&self, on: Enchantment, slot: &str) -> Vec<(String, AttributeModifier)> {
        let Some(rest) = self.rest(on) else {
            return Vec::new();
        };
        let works = rest.slots.iter().any(|group| match group.as_str() {
            "any" => true,
            "hand" => matches!(slot, "mainhand" | "offhand"),
            "armor" => matches!(slot, "head" | "chest" | "legs" | "feet"),
            name => name == slot,
        });
        let effects = rest.attributes.iter().filter(|_| works);
        effects.map(|e| e.on(on.level, slot)).collect()
    }

    /// The chance that one enchantment spares a tool a point of wear.
    #[must_use]
    pub fn spare_chance(&self, on: Enchantment) -> f32 {
        let spared = self.rest(on).and_then(|r| r.spared);
        spared.map_or(0.0, |(part, of)| {
            let of = of.at(on.level);
            if of > 0.0 {
                part.at(on.level) / of
            } else {
                0.0
            }
        })
    }

    /// The durability that an experience point repairs on an item with the enchantment.
    #[must_use]
    pub fn repair_per_point(&self, on: Enchantment) -> Option<f32> {
        self.rest(on)?.repair
    }

    /// Whether the item may not be taken off.
    #[must_use]
    pub fn binds(&self, on: Enchantment) -> bool {
        self.rest(on).is_some_and(|r| r.binds)
    }

    /// Whether the item is gone when its owner dies.
    #[must_use]
    pub fn vanishes(&self, on: Enchantment) -> bool {
        self.rest(on).is_some_and(|r| r.vanishes)
    }
}

/// Reads one attribute effect; `None` for one that a fight reads itself.
pub(super) fn attribute(path: &Path, effect: &Value) -> Result<Option<Effect>, DataError> {
    let plain = |value: &Value| {
        let name = value.as_str()?;
        Some(name.strip_prefix("minecraft:").unwrap_or(name).to_owned())
    };
    let operation = match effect["operation"].as_str() {
        Some("add_value") => Operation::AddValue,
        Some("add_multiplied_base") => Operation::AddMultipliedBase,
        Some("add_multiplied_total") => Operation::AddMultipliedTotal,
        _ => return Err(content(path, "an unknown attribute operation")),
    };
    let amount = &effect["amount"];
    let amount = match amount["type"].as_str() {
        Some("minecraft:linear") => Amount::Linear(super::parse::linear(path, amount)?),
        Some("minecraft:levels_squared") => Amount::Squared(number(path, &amount["added"])?),
        // Sweeping edge's share.
        Some("minecraft:fraction") => return Ok(None),
        // A plain number is the same at every level.
        _ => Amount::Linear(Linear {
            base: number(path, amount)?,
            per_level: 0.0,
        }),
    };
    let (Some(attribute), Some(id)) = (plain(&effect["attribute"]), plain(&effect["id"])) else {
        return Err(content(path, "an attribute effect without a name"));
    };
    Ok(Some(Effect {
        attribute,
        id,
        operation,
        amount,
    }))
}

/// Reads them from the file of one enchantment.
pub(super) fn parse(path: &Path, file: &Value) -> Result<Rest, DataError> {
    let effects = &file["effects"];
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let slots = file["slots"].as_array().into_iter().flatten();
    let mut rest = Rest {
        slots: slots.filter_map(text).collect(),
        binds: effects.get("minecraft:prevent_armor_change").is_some(),
        vanishes: effects.get("minecraft:prevent_equipment_drop").is_some(),
        footing: footing::parse(path, effects)?,
        ..Rest::default()
    };
    let attributes = effects["minecraft:attributes"].as_array();
    for effect in attributes.into_iter().flatten() {
        rest.attributes.extend(attribute(path, effect)?);
    }
    // The last entry is the one for everything but armour.
    let wear = effects["minecraft:item_damage"].as_array();
    if let Some(wear) = wear.and_then(|w| w.last()) {
        let chance = &wear["effect"]["chance"];
        rest.spared = Some((
            super::parse::linear(path, &chance["numerator"])?,
            super::parse::linear(path, &chance["denominator"])?,
        ));
    }
    let repair = &effects["minecraft:repair_with_xp"][0];
    if !repair.is_null() {
        rest.repair = Some(number(path, &repair["effect"]["factor"])?);
    }
    Ok(rest)
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "vanilla reads them as floats"
)]
pub(super) fn number(path: &Path, value: &Value) -> Result<f32, DataError> {
    value
        .as_f64()
        .map(|v| v as f32)
        .ok_or_else(|| content(path, "not a number"))
}
