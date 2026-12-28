//! The predicate of an entity, one key for each thing that it asks.

use serde_json::Value;

use super::predicate::{LOCATION, RANGE_FORM, WHOLE_RANGE};
use super::shared::BOOL;
use crate::form::{Check, Field, Form, once, opt};
use crate::full;

static FLAGS: [Field; 9] = [
    opt("is_on_ground", &BOOL),
    opt("is_on_fire", &BOOL),
    opt("is_sneaking", &BOOL),
    opt("is_sprinting", &BOOL),
    opt("is_swimming", &BOOL),
    opt("is_flying", &BOOL),
    opt("is_baby", &BOOL),
    opt("is_in_water", &BOOL),
    opt("is_fall_flying", &BOOL),
];
static MOVEMENT: [Field; 7] = [
    opt("x", &RANGE_FORM),
    opt("y", &RANGE_FORM),
    opt("z", &RANGE_FORM),
    opt("speed", &RANGE_FORM),
    opt("horizontal_speed", &RANGE_FORM),
    opt("vertical_speed", &RANGE_FORM),
    opt("fall_distance", &RANGE_FORM),
];
static FOOD: [Field; 2] = [opt("level", &WHOLE_RANGE), opt("saturation", &RANGE_FORM)];
static PLAYER: [Field; 3] = [
    opt("level", &WHOLE_RANGE),
    opt("food", &Form::Object(&FOOD)),
    opt(
        "gamemode",
        &Form::List(&Form::Word(&[
            "survival",
            "creative",
            "adventure",
            "spectator",
        ])),
    ),
];

fn form(key: &str) -> Option<Form> {
    Some(match key {
        "entity_type" => Form::Entries("entity_type"),
        "location" | "stepping_on" | "movement_affected_by" => Form::Custom(location),
        "movement" => Form::Object(&MOVEMENT),
        "flags" => Form::Object(&FLAGS),
        "periodic_tick" => Form::Int(1, i32::MAX.into()),
        "vehicle" | "passenger" | "targeted_entity" => Form::Custom(entity),
        "type_specific/player" => Form::Object(&PLAYER),
        _ => return None,
    })
}

fn location(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    check.value(&LOCATION, value)
}

fn entity(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let map = value.as_object().ok_or("expected an object")?;
    once(map)?;
    for (key, value) in map {
        let name = full(key);
        let short = name.strip_prefix("minecraft:").unwrap_or(&name);
        let form = form(short).ok_or_else(|| format!("orewyn does not check `{name}`"))?;
        check
            .value(&form, value)
            .map_err(|e| format!("{short}: {e}"))?;
    }
    Ok(())
}

pub(super) static ENTITY: Form = Form::Custom(entity);
