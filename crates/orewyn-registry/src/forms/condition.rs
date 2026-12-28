//! The conditions of an effect, which are loot conditions.

use serde_json::Value;

use super::effects::LEVEL;
use super::entity::ENTITY;
use super::predicate::{DAMAGE_SOURCE, ITEM_PREDICATE, LOCATION};
use super::shared::{ANY_INT, BOOL, NUMBER};
use crate::form::{Check, Field, Form, Variant, opt, req};
use crate::full;

/// What a condition of each kind of component may look at.
pub(super) const DAMAGE: &[&str] = &[
    "this",
    "attacker",
    "direct_attacker",
    "damage_source",
    "origin",
];
pub(super) const ITEM: &[&str] = &["tool"];
pub(super) const MOVED: &[&str] = &["this", "origin", "enchantment_active"];
pub(super) const HIT_BLOCK: &[&str] = &["this", "origin", "block_state"];
pub(super) const ENTITY_ONLY: &[&str] = &["this", "origin"];

static BY_LEVEL: [Field; 1] = [req("amount", &LEVEL)];
static CONSTANT: [Field; 1] = [req("value", &NUMBER)];
static UNIFORM: [Field; 2] = [req("min", &NUMBER), req("max", &NUMBER)];
static CHANCES: [Variant; 3] = [
    ("enchantment_level", &BY_LEVEL),
    ("constant", &CONSTANT),
    ("uniform", &UNIFORM),
];

fn chance(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    if value.is_number() {
        return check.value(&NUMBER, value);
    }
    check.value(&Form::Dispatch("type", &CHANCES), value)
}

static TERMS: [Field; 1] = [req("terms", &Form::List(&REQUIREMENTS))];
static TERM: [Field; 1] = [req("term", &REQUIREMENTS)];
static ENTITY_PROPERTIES: [Field; 2] = [
    opt("predicate", &ENTITY),
    req(
        "entity",
        &Form::Word(&["this", "attacker", "direct_attacker"]),
    ),
];
static SOURCE: [Field; 1] = [opt("predicate", &DAMAGE_SOURCE)];
static LOCATION_CHECK: [Field; 4] = [
    opt("predicate", &LOCATION),
    opt("offsetX", &ANY_INT),
    opt("offsetY", &ANY_INT),
    opt("offsetZ", &ANY_INT),
];
static TOOL: [Field; 1] = [opt("predicate", &ITEM_PREDICATE)];
static CHANCE: [Field; 1] = [req("chance", &Form::Custom(chance))];
static WEATHER: [Field; 2] = [opt("raining", &BOOL), opt("thundering", &BOOL)];
static ACTIVE: [Field; 1] = [req("active", &BOOL)];
static VARIANTS: [Variant; 10] = [
    ("all_of", &TERMS),
    ("any_of", &TERMS),
    ("inverted", &TERM),
    ("entity_properties", &ENTITY_PROPERTIES),
    ("damage_source_properties", &SOURCE),
    ("location_check", &LOCATION_CHECK),
    ("match_tool", &TOOL),
    ("random_chance", &CHANCE),
    ("weather_check", &WEATHER),
    ("enchantment_active_check", &ACTIVE),
];

/// What the condition `value` looks at.
fn needs(value: &Value) -> Option<&str> {
    let name = value.get("type").and_then(Value::as_str)?;
    Some(match full(name).strip_prefix("minecraft:")? {
        "entity_properties" => value.get("entity").and_then(Value::as_str)?,
        "damage_source_properties" => "damage_source",
        "location_check" => "origin",
        "match_tool" => "tool",
        "enchantment_active_check" => "enchantment_active",
        _ => return None,
    })
}

fn requirement(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    check.value(&Form::Dispatch("type", &VARIANTS), value)?;
    match needs(value) {
        Some(needs) if !check.params.contains(&needs) => {
            Err(format!("a condition cannot look at `{needs}` here"))
        }
        _ => Ok(()),
    }
}

/// One condition.
pub(super) static REQUIREMENTS: Form = Form::Custom(requirement);
