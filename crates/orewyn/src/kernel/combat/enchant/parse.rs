//! The parts of an enchantment's data that a fight reads.

use std::path::Path;

use serde_json::Value;

use super::{Entry, Linear, tools};
use crate::kernel::combat::data::{DataError, content};
use crate::kernel::combat::source::DamageTag;

pub(super) fn parse(path: &Path, file: &Value) -> Result<Entry, DataError> {
    let effects = &file["effects"];
    let mut entry = Entry::default();
    let first = |key: &str| &effects[key][0];
    let protection = first("minecraft:damage_protection");
    if !protection.is_null() {
        entry.protection = linear(path, &protection["effect"]["value"])?;
        let tags = protection["requirements"]["predicate"]["tags"].as_array();
        for required in tags.into_iter().flatten() {
            if required["expected"] == Value::Bool(true) {
                let id = required["id"].as_str().unwrap_or_default();
                let name = id.strip_prefix("#minecraft:").unwrap_or(id);
                let tag = DamageTag::ALL.iter().find(|(_, file)| *file == name);
                entry.only = Some(tag.ok_or_else(|| content(path, format!("tag {id}")))?.0);
            }
        }
    }
    for (key, slot) in [
        ("minecraft:damage", &mut entry.damage),
        ("minecraft:knockback", &mut entry.knockback),
        (
            "minecraft:armor_effectiveness",
            &mut entry.armor_effectiveness,
        ),
    ] {
        // What is only for arrows, a shot reads itself.
        if !first(key).is_null() && !super::ranged::of_arrows(first(key)) {
            *slot = linear(path, &first(key)["effect"]["value"])?;
        }
    }
    let after = first("minecraft:post_attack");
    match after["effect"]["type"].as_str() {
        Some("minecraft:ignite") => {
            entry.ignite = linear(path, &after["effect"]["duration"])?;
        }
        Some("minecraft:all_of") => {
            let damage = &after["effect"]["effects"][0];
            if damage["damage_type"] == "minecraft:thorns" {
                entry.thorns_chance = linear(path, &after["requirements"]["chance"]["amount"])?;
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "vanilla reads them as floats"
                )]
                let number = |key: &str| damage[key].as_f64().map(|v| v as f32);
                let range = number("min_damage").zip(number("max_damage"));
                entry.thorns_damage = range.ok_or_else(|| content(path, "no thorns damage"))?;
            }
        }
        _ => {}
    }
    let attribute = first("minecraft:attributes");
    if attribute["attribute"] == "minecraft:sweeping_damage_ratio" {
        entry.sweep_numerator = linear(path, &attribute["amount"]["numerator"])?;
        entry.sweep_denominator = linear(path, &attribute["amount"]["denominator"])?;
    }
    entry.rest = tools::parse(path, file)?;
    entry.ranged = super::ranged::parse(path, effects)?;
    entry.special = super::special::parse(path, effects)?;
    Ok(entry)
}

pub(super) fn linear(path: &Path, value: &Value) -> Result<Linear, DataError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "vanilla reads them as floats"
    )]
    let number = |key: &str| {
        value[key]
            .as_f64()
            .map(|v| v as f32)
            .ok_or_else(|| content(path, format!("no linear {key}")))
    };
    Ok(Linear {
        base: number("base")?,
        per_level: number("per_level_above_first")?,
    })
}
