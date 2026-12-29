//! What an effect does in the world.

use serde_json::Value;

use super::level::LEVEL;
use crate::form::{Check, Field, Form, Variant, opt, req, single};
use crate::forms::predicate::{BLOCK_PREDICATE, BLOCK_STATE};
use crate::forms::shared::{ANY_INT, BOOL, IDENTIFIER, NUMBER, PARTICLE, POSITIVE, SOUND};

const VECTOR: Form = Form::Custom(vector);
const OFFSET: Form = Form::Custom(offset);

fn three(value: &Value, form: &Form, check: &mut Check<'_>) -> Result<(), String> {
    let parts = value.as_array().filter(|p| p.len() == 3);
    let parts = parts.ok_or("expected three numbers")?;
    parts.iter().try_for_each(|v| check.value(form, v))
}

fn vector(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    three(value, &NUMBER, check)
}

fn offset(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    three(value, &ANY_INT, check)
}

static RANGED: [Field; 2] = [req("min_inclusive", &NUMBER), req("max_exclusive", &NUMBER)];
static EXACT: [Field; 1] = [req("value", &NUMBER)];
static PROVIDERS: [Variant; 2] = [("uniform", &RANGED), ("constant", &EXACT)];

/// A number from a range: the constant and the uniform kind.
fn provider(value: &Value, check: &mut Check<'_>, min: f64, max: f64) -> Result<(), String> {
    if value.is_number() {
        return check.value(&Form::Num(min, max), value);
    }
    check.value(&Form::Dispatch("type", &PROVIDERS), value)?;
    let low = value.get("min_inclusive").or_else(|| value.get("value"));
    let high = value.get("max_exclusive").or_else(|| value.get("value"));
    let (low, high) = (low.and_then(Value::as_f64), high.and_then(Value::as_f64));
    // A range must be wider than nothing, as the client's `float` sees it.
    let ranged = value.get("value").is_none();
    match (low.map(single), high.map(single)) {
        (Some(low), Some(high))
            if low >= single(min) && high <= single(max) && (!ranged || low < high) =>
        {
            Ok(())
        }
        _ => Err(format!("expected a range within {min} to {max}")),
    }
}

fn volume(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    provider(value, check, 1.0e-5, 10.0)
}

fn pitch(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    provider(value, check, 1.0e-5, 2.0)
}

fn speed(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    provider(value, check, f64::MIN, f64::MAX)
}

const SPEED: Form = Form::Custom(speed);
/// The most sounds of one list.
const MAX_SOUNDS: usize = 255;

fn sounds(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let Some(list) = value.as_array() else {
        return check.value(&SOUND, value);
    };
    if list.len() > MAX_SOUNDS {
        return Err(format!("more than {MAX_SOUNDS} sounds"));
    }
    list.iter().try_for_each(|sound| check.value(&SOUND, sound))
}

const SOUNDS: Form = Form::Custom(sounds);

static MOB_EFFECT: [Field; 5] = [
    req("to_apply", &Form::Entries("mob_effect")),
    req("min_duration", &LEVEL),
    req("max_duration", &LEVEL),
    req("min_amplifier", &LEVEL),
    req("max_amplifier", &LEVEL),
];
static AMOUNT: [Field; 1] = [req("amount", &LEVEL)];
static DAMAGE: [Field; 3] = [
    req("min_damage", &LEVEL),
    req("max_damage", &LEVEL),
    req("damage_type", &Form::Entry("damage_type")),
];
// The weight is bounded, so that those of a list cannot add up to more than an `int`.
static BLOCK_PARTICLE: [Field; 4] = [
    req("particle", &PARTICLE),
    opt("scaling", &NUMBER),
    opt("speed", &NUMBER),
    req("weight", &Form::Int(0, 65_535)),
];
static EXPLODE: [Field; 12] = [
    opt("attribute_to_user", &BOOL),
    opt("damage_type", &Form::Entry("damage_type")),
    opt("knockback_multiplier", &LEVEL),
    opt("immune_blocks", &Form::Entries("block")),
    opt("offset", &VECTOR),
    req("radius", &LEVEL),
    opt("create_fire", &BOOL),
    req(
        "block_interaction",
        &Form::Word(&["none", "block", "mob", "tnt", "trigger"]),
    ),
    opt("small_particle", &PARTICLE),
    opt("large_particle", &PARTICLE),
    opt(
        "block_particles",
        &Form::List(&Form::Object(&BLOCK_PARTICLE)),
    ),
    opt("sound", &SOUND),
];
static IGNITE: [Field; 1] = [req("duration", &LEVEL)];
static IMPULSE: [Field; 3] = [
    req("direction", &VECTOR),
    req("coordinate_scale", &VECTOR),
    req("magnitude", &LEVEL),
];
static PLAY: [Field; 3] = [
    req("sound", &SOUNDS),
    req("volume", &Form::Custom(volume)),
    req("pitch", &Form::Custom(pitch)),
];
static REPLACE: [Field; 4] = [
    opt("offset", &OFFSET),
    opt("predicate", &BLOCK_PREDICATE),
    req("block_state", &BLOCK_STATE),
    opt("trigger_game_event", &Form::Entry("game_event")),
];
static DISK: [Field; 6] = [
    req("radius", &LEVEL),
    req("height", &LEVEL),
    opt("offset", &OFFSET),
    opt("predicate", &BLOCK_PREDICATE),
    req("block_state", &BLOCK_STATE),
    opt("trigger_game_event", &Form::Entry("game_event")),
];
static FUNCTION: [Field; 1] = [req("function", &IDENTIFIER)];
static PROPERTIES: [Field; 3] = [
    req("properties", &Form::Map(&Form::Str)),
    opt("offset", &OFFSET),
    opt("trigger_game_event", &Form::Entry("game_event")),
];
static POSITION: [Field; 3] = [
    req("type", &Form::Word(&["entity_position", "in_bounding_box"])),
    opt("offset", &NUMBER),
    opt("scale", &POSITIVE),
];
static VELOCITY: [Field; 2] = [opt("movement_scale", &NUMBER), opt("base", &SPEED)];

fn position(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    check.object(&POSITION, value, None)?;
    let entity = value.get("type").and_then(Value::as_str) == Some("entity_position");
    let scaled = value
        .get("scale")
        .and_then(Value::as_f64)
        .is_some_and(|s| (single(s) - 1.0).abs() > 0.0);
    (!(entity && scaled))
        .then_some(())
        .ok_or_else(|| "an entity position cannot be scaled".into())
}

static PARTICLES: [Field; 6] = [
    req("particle", &PARTICLE),
    req("horizontal_position", &Form::Custom(position)),
    req("vertical_position", &Form::Custom(position)),
    req("horizontal_velocity", &Form::Object(&VELOCITY)),
    req("vertical_velocity", &Form::Object(&VELOCITY)),
    opt("speed", &SPEED),
];
static SUMMON: [Field; 2] = [
    req("entity", &Form::Entries("entity_type")),
    opt("join_team", &BOOL),
];
static ALL_ENTITY: [Field; 1] = [req("effects", &Form::List(&ENTITY_EFFECT))];
static ALL_LOCATION: [Field; 1] = [req("effects", &Form::List(&LOCATION_EFFECT))];
static ATTRIBUTE: [Field; 4] = [
    req("id", &IDENTIFIER),
    req("attribute", &Form::Entry("attribute")),
    req("amount", &LEVEL),
    req(
        "operation",
        &Form::Word(&["add_value", "add_multiplied_base", "add_multiplied_total"]),
    ),
];

/// The entity effects, then `more` variants.
macro_rules! effects {
    ($($more:expr),*) => {
        [
            ("apply_mob_effect", &MOB_EFFECT),
            ("change_item_damage", &AMOUNT),
            ("damage_entity", &DAMAGE),
            ("explode", &EXPLODE),
            ("ignite", &IGNITE),
            ("apply_impulse", &IMPULSE),
            ("apply_exhaustion", &AMOUNT),
            ("play_sound", &PLAY),
            ("replace_block", &REPLACE),
            ("replace_disk", &DISK),
            ("run_function", &FUNCTION),
            ("set_block_properties", &PROPERTIES),
            ("spawn_particles", &PARTICLES),
            ("summon_entity", &SUMMON),
            $($more),*
        ]
    };
}
static ENTITY_VARIANTS: [Variant; 15] = effects![("all_of", &ALL_ENTITY)];
static LOCATION_VARIANTS: [Variant; 16] =
    effects![("all_of", &ALL_LOCATION), ("attribute", &ATTRIBUTE)];

/// What an effect does to an entity or at its place.
pub(crate) static ENTITY_EFFECT: Form = Form::Dispatch("type", &ENTITY_VARIANTS);
/// What an effect does while the entity is at a place.
pub(crate) static LOCATION_EFFECT: Form = Form::Dispatch("type", &LOCATION_VARIANTS);
