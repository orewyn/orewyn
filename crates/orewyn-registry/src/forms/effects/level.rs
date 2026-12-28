//! Numbers that grow with the level, and what is done to a value of the game.

use serde_json::Value;

use crate::form::{Check, Field, Form, Variant, req};
use crate::forms::shared::NUMBER;

static BASE: [Field; 1] = [req("added", &NUMBER)];
static LINEAR: [Field; 2] = [req("base", &NUMBER), req("per_level_above_first", &NUMBER)];
static FRACTION: [Field; 2] = [req("numerator", &LEVEL), req("denominator", &LEVEL)];
static LOOKUP: [Field; 2] = [req("values", &Form::List(&NUMBER)), req("fallback", &LEVEL)];
static EXPONENT: [Field; 2] = [req("base", &LEVEL), req("power", &LEVEL)];
static CONSTANT: [Field; 1] = [req("value", &NUMBER)];
static CLAMPED: [Field; 3] = [
    req("value", &LEVEL),
    req("min", &NUMBER),
    req("max", &NUMBER),
];
static VARIANTS: [Variant; 7] = [
    ("linear", &LINEAR),
    ("levels_squared", &BASE),
    ("clamped", &CLAMPED),
    ("fraction", &FRACTION),
    ("lookup", &LOOKUP),
    ("exponent", &EXPONENT),
    ("constant", &CONSTANT),
];

fn level(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    if value.is_number() {
        return Ok(());
    }
    check.value(&Form::Dispatch("type", &VARIANTS), value)?;
    let (min, max) = (value.get("min"), value.get("max"));
    match (min.and_then(Value::as_f64), max.and_then(Value::as_f64)) {
        (Some(min), Some(max)) if max <= min => Err("`max` must be larger than `min`".into()),
        _ => Ok(()),
    }
}

/// A number, or one that the level of the enchantment gives.
pub(crate) static LEVEL: Form = Form::Custom(level);

static SET: [Field; 1] = [req("value", &LEVEL)];
static MULTIPLY: [Field; 1] = [req("factor", &LEVEL)];
static BINOMIAL: [Field; 1] = [req("chance", &LEVEL)];
static ALL: [Field; 1] = [req("effects", &Form::List(&VALUE))];
static POWER: [Field; 2] = [req("base", &LEVEL), req("exponent", &LEVEL)];
static VALUES: [Variant; 6] = [
    ("add", &SET),
    ("set", &SET),
    ("multiply", &MULTIPLY),
    ("remove_binomial", &BINOMIAL),
    ("all_of", &ALL),
    ("exponential", &POWER),
];

/// What an effect does to a number of the game.
pub(crate) static VALUE: Form = Form::Dispatch("type", &VALUES);
