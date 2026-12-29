//! The predicates of places, blocks, items and damage, and block states.

use serde_json::Value;

use super::entity::ENTITY;
use super::shared::{BOOL, IDENTIFIER, NUMBER};
use crate::form::{Check, Field, Form, Variant, id, opt, req};

static RANGE: [Field; 2] = [opt("min", &NUMBER), opt("max", &NUMBER)];

/// A number, or a `min` and a `max` of one.
fn range(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    if value.is_number() {
        return Ok(());
    }
    check.object(&RANGE, value, None)?;
    let bound = |key| value.get(key).and_then(Value::as_f64);
    match (bound("min"), bound("max")) {
        (Some(min), Some(max)) if min > max => Err("`min` is larger than `max`".into()),
        _ => Ok(()),
    }
}

fn whole_range(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let int = |v: &Value| v.as_i64().is_some_and(|n| i32::try_from(n).is_ok());
    let whole = |v: Option<&Value>| v.is_none_or(int);
    let fits = whole(Some(value).filter(|v| v.is_number()))
        && whole(value.get("min"))
        && whole(value.get("max"));
    if !fits {
        return Err("expected whole numbers".into());
    }
    range(value, check)
}

pub(super) const RANGE_FORM: Form = Form::Custom(range);
pub(super) const WHOLE_RANGE: Form = Form::Custom(whole_range);

/// The values of the state of a block that is asked for: a value or a range of values.
const STATE: Form = Form::Map(&Form::Either(&[&Form::Str, &Form::Object(&STATE_RANGE)]));
static STATE_RANGE: [Field; 2] = [opt("min", &Form::Str), opt("max", &Form::Str)];

static BLOCKS: [Field; 2] = [opt("blocks", &Form::Entries("block")), opt("state", &STATE)];
static FLUID: [Field; 2] = [opt("fluids", &Form::Entries("fluid")), opt("state", &STATE)];
static LIGHT: [Field; 1] = [opt("light", &WHOLE_RANGE)];
static POSITION: [Field; 3] = [
    opt("x", &RANGE_FORM),
    opt("y", &RANGE_FORM),
    opt("z", &RANGE_FORM),
];
static PLACE: [Field; 8] = [
    opt("position", &Form::Object(&POSITION)),
    opt("biomes", &Form::Entries("worldgen/biome")),
    opt("dimension", &IDENTIFIER),
    opt("smokey", &BOOL),
    opt("light", &Form::Object(&LIGHT)),
    opt("block", &Form::Object(&BLOCKS)),
    opt("fluid", &Form::Object(&FLUID)),
    opt("can_see_sky", &BOOL),
];
pub(super) static LOCATION: Form = Form::Object(&PLACE);

static ITEM: [Field; 2] = [
    opt("items", &Form::Entries("item")),
    opt("count", &WHOLE_RANGE),
];
pub(super) static ITEM_PREDICATE: Form = Form::Object(&ITEM);

static TAGGED: [Field; 2] = [
    req("id", &Form::HashTag("damage_type")),
    req("expected", &BOOL),
];
static SOURCE: [Field; 4] = [
    opt("tags", &Form::List(&Form::Object(&TAGGED))),
    opt("direct_entity", &ENTITY),
    opt("source_entity", &ENTITY),
    opt("is_direct", &BOOL),
];
pub(super) static DAMAGE_SOURCE: Form = Form::Object(&SOURCE);

/// How far a predicate may look, in each direction.
const NEAR: Form = Form::Int(-16, 16);

fn vec3(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let parts = value.as_array().filter(|p| p.len() == 3);
    let parts = parts.ok_or("expected three numbers")?;
    parts.iter().try_for_each(|v| check.value(&NEAR, v))
}
const OFFSET: Form = Form::Custom(vec3);

static ALL: [Field; 1] = [req("predicates", &Form::List(&BLOCK_PREDICATE))];
static NOT: [Field; 1] = [req("predicate", &BLOCK_PREDICATE)];
static MATCH_BLOCKS: [Field; 2] = [
    opt("offset", &OFFSET),
    req("blocks", &Form::Entries("block")),
];
static MATCH_TAG: [Field; 2] = [opt("offset", &OFFSET), req("tag", &IDENTIFIER)];
static MATCH_FLUIDS: [Field; 3] = [
    opt("offset", &OFFSET),
    req("fluids", &Form::Entries("fluid")),
    opt("state", &STATE),
];
static UNOBSTRUCTED: [Field; 1] = [opt("offset", &OFFSET)];
static NOTHING: [Field; 0] = [];
static VARIANTS: [Variant; 9] = [
    ("all_of", &ALL),
    ("any_of", &ALL),
    ("not", &NOT),
    ("matching_blocks", &MATCH_BLOCKS),
    ("matching_block_tag", &MATCH_TAG),
    ("matching_fluids", &MATCH_FLUIDS),
    ("unobstructed", &UNOBSTRUCTED),
    ("inside_world_bounds", &UNOBSTRUCTED),
    ("true", &NOTHING),
];
/// A predicate of the blocks around a place, as world generation writes it.
pub(super) static BLOCK_PREDICATE: Form = Form::Dispatch("type", &VARIANTS);

static STATE_FIELDS: [Field; 2] = [
    req("id", &Form::Entry("block")),
    opt("properties", &Form::Map(&Form::Str)),
];

fn block_state(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    check.object(&STATE_FIELDS, value, None)?;
    let block = value.get("id").map(id).transpose()?.unwrap_or_default();
    let properties = value.get("properties").and_then(Value::as_object);
    for (name, v) in properties.into_iter().flatten() {
        let v = v.as_str().unwrap_or_default();
        if !check.known.property(&block, name, v) {
            return Err(format!(
                "`{block}` has no property `{name}` with the value `{v}`"
            ));
        }
    }
    Ok(())
}

/// A block with its state.
pub(super) static BLOCK_STATE: Form = Form::Custom(block_state);
