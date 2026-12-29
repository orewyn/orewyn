//! The inputs of a dialog.

use serde_json::Value;

use super::actions::variable;
use super::{FLAG, WIDTH, text};
use crate::form::{Check, Field, Form, opt, req};
use text::TEXT;

const NUMBER: Form = Form::Num(f32::MIN as f64, f32::MAX as f64);

static BOOLEAN: [Field; 5] = [
    req("key", &Form::Custom(key)),
    req("label", &TEXT),
    opt("initial", &FLAG),
    opt("on_true", &Form::Str),
    opt("on_false", &Form::Str),
];
static OPTION: [Field; 3] = [
    req("id", &Form::Str),
    opt("display", &TEXT),
    opt("initial", &FLAG),
];
static SINGLE_OPTION: [Field; 5] = [
    req("key", &Form::Custom(key)),
    req("label", &TEXT),
    opt("label_visible", &FLAG),
    opt("width", &WIDTH),
    req("options", &Form::Custom(options)),
];
static MULTILINE: [Field; 2] = [
    opt("max_lines", &super::COUNT),
    opt("height", &Form::Int(1, 512)),
];
static TEXT_INPUT: [Field; 7] = [
    req("key", &Form::Custom(key)),
    req("label", &TEXT),
    opt("label_visible", &FLAG),
    opt("width", &WIDTH),
    opt("initial", &Form::Str),
    opt("max_length", &super::COUNT),
    opt("multiline", &Form::Object(&MULTILINE)),
];
static NUMBER_RANGE: [Field; 8] = [
    req("key", &Form::Custom(key)),
    req("label", &TEXT),
    opt("label_format", &Form::Str),
    opt("width", &WIDTH),
    req("start", &NUMBER),
    req("end", &NUMBER),
    opt("initial", &NUMBER),
    opt(
        "step",
        &Form::Num(f32::MIN_POSITIVE as f64, f32::MAX as f64),
    ),
];

const ONE: Form = Form::Either(&[&Form::Str, &Form::Object(&OPTION)]);

const INPUT: Form = Form::Dispatch(
    "type",
    &[
        ("boolean", &BOOLEAN),
        ("single_option", &SINGLE_OPTION),
        ("text", &TEXT_INPUT),
        ("number_range", &NUMBER_RANGE),
    ],
);
pub(super) const INPUTS: Form = Form::Custom(inputs);

fn inputs(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    check.value(&Form::List(&INPUT), value)?;
    value.as_array().into_iter().flatten().try_for_each(limits)
}

/// What the client checks of an input beyond the form of its keys.
fn limits(input: &Value) -> Result<(), String> {
    if let Some(initial) = input.get("initial").and_then(Value::as_str) {
        let most = input
            .get("max_length")
            .and_then(Value::as_u64)
            .unwrap_or(32);
        let long = u64::try_from(initial.encode_utf16().count()).unwrap_or(u64::MAX);
        if long > most {
            return Err("the `initial` text is longer than `max_length`".into());
        }
    }
    let number = |key: &str| input.get(key).and_then(Value::as_f64);
    if let (Some(start), Some(end), Some(initial)) =
        (number("start"), number("end"), number("initial"))
        && !(start.min(end)..=start.max(end)).contains(&initial)
    {
        return Err("the `initial` number is not between `start` and `end`".into());
    }
    Ok(())
}

fn key(value: &Value, _: &mut Check<'_>) -> Result<(), String> {
    let key = value.as_str().filter(|k| variable(k));
    key.map(drop)
        .ok_or_else(|| format!("`{value}` is no key of letters, digits and `_`"))
}

/// One option or more, each its ID or an object, and at most one that starts chosen.
fn options(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let options = value.as_array().filter(|o| !o.is_empty());
    let options = options.ok_or("expected a list with an option in it")?;
    options.iter().try_for_each(|o| check.value(&ONE, o))?;
    let chosen = options.iter().filter(|o| {
        let initial = o.get("initial");
        initial.is_some_and(|i| i == &Value::from(true) || i == &Value::from(1))
    });
    (chosen.count() <= 1)
        .then_some(())
        .ok_or_else(|| "more than one option is `initial`".into())
}
