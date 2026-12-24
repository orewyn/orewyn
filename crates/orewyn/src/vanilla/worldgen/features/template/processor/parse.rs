//! Processor lists from the worldgen data.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::rules::{Modifier, PosTest};
use super::{Processor, Rule};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::{BlockSet, parse_state};
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::RuleTest;
use crate::vanilla::worldgen::features::provider::{bad, type_of};

fn short(name: &str) -> &str {
    name.strip_prefix("minecraft:").unwrap_or(name)
}

/// Reads a processor list: its name or an inline object.
///
/// # Errors
/// When the data is missing or holds an unknown processor.
pub(in crate::vanilla::worldgen::features) fn parse_processors(
    lib: &Library,
    v: &Value,
) -> Result<Vec<Processor>, DataError> {
    let named;
    let list = match v {
        Value::String(name) => {
            named = lib.data().read("processor_list", name)?;
            &named
        }
        _ => v,
    };
    list["processors"]
        .as_array()
        .ok_or_else(|| bad("processors"))?
        .iter()
        .map(|p| one(lib, p))
        .collect()
}

fn one(lib: &Library, v: &Value) -> Result<Processor, DataError> {
    let ty = v["processor_type"].as_str().unwrap_or_else(|| type_of(v));
    Ok(match short(ty) {
        "block_rot" => Processor::Rot {
            integrity: java::d2f(v["integrity"].as_f64().ok_or_else(|| bad("integrity"))?),
            blocks: v.get("rottable_blocks").map(BlockSet::parse).transpose()?,
        },
        "protected_blocks" => Processor::Protected(BlockSet::parse(&v["value"])?),
        "rule" => Processor::Rules(
            v["rules"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| rule(lib, r))
                .collect::<Result<_, _>>()?,
        ),
        "capped" => Processor::Capped {
            delegate: Box::new(one(lib, &v["delegate"])?),
            limit: java::wide_index(
                v["limit"]
                    .as_u64()
                    .ok_or_else(|| bad("capped limit that is not a number"))?,
            ),
        },
        "block_age" => Processor::Age {
            mossiness: java::d2f(v["mossiness"].as_f64().ok_or_else(|| bad("mossiness"))?),
        },
        "lava_submerged_block" => Processor::LavaSubmerged,
        "blackstone_replace" => Processor::Blackstone,
        other => return Err(bad(format!("structure processor {other}"))),
    })
}

fn rule(lib: &Library, v: &Value) -> Result<Rule, DataError> {
    let registry = &lib.shared.registry;
    Ok(Rule {
        input: RuleTest::parse(registry, &v["input_predicate"])?,
        location: RuleTest::parse(registry, &v["location_predicate"])?,
        position: position(&v["position_predicate"])?,
        output: parse_state(registry, &v["output_state"])?,
        modifier: modifier(&v["block_entity_modifier"])?,
    })
}

fn position(v: &Value) -> Result<PosTest, DataError> {
    let number = |key: &str| v[key].as_f64().unwrap_or(0.0);
    let ty = v["predicate_type"].as_str().map(short);
    let axis = match ty {
        None | Some("always_true") => return Ok(PosTest::Always),
        Some("linear_pos") => None,
        Some("axis_aligned_linear_pos") => Some(match v["axis"].as_str() {
            Some("x") => 0,
            Some("z") => 2,
            _ => 1,
        }),
        Some(other) => return Err(bad(format!("position test {other}"))),
    };
    Ok(PosTest::Linear {
        chance: (
            java::d2f(number("min_chance")),
            java::d2f(number("max_chance")),
        ),
        distance: (java::d2i(number("min_dist")), java::d2i(number("max_dist"))),
        axis,
    })
}

fn modifier(v: &Value) -> Result<Modifier, DataError> {
    Ok(match v["type"].as_str().map(short) {
        None | Some("passthrough") => Modifier::Passthrough,
        Some("clear") => Modifier::Clear,
        Some("append_loot") => Modifier::AppendLoot(
            v["loot_table"]
                .as_str()
                .ok_or_else(|| bad("append_loot table"))?
                .to_owned(),
        ),
        Some(other) => return Err(bad(format!("block entity modifier {other}"))),
    })
}
