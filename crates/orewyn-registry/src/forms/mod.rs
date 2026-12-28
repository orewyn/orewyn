//! The form of an entry of each registry.

mod attributes;
mod biome;
mod condition;
mod effects;
mod enchantment;
mod entity;
mod predicate;
mod shared;

use crate::form::{Field, Form, opt, req};

pub(crate) use biome::sent as sent_biome;

use shared::{IDENTIFIER, NUMBER, SOUND, TEXT};

const POSITIVE: Form = Form::Num(f64::MIN_POSITIVE, f64::MAX);
const SIZE: Form = Form::Int(1, 16);
const NOT_NEGATIVE: Form = Form::Int(0, i32::MAX as i64);

static BANNER_PATTERN: [Field; 2] = [
    req("asset_id", &IDENTIFIER),
    req("translation_key", &Form::Str),
];
static DAMAGE_TYPE: [Field; 5] = [
    req("message_id", &Form::Str),
    req(
        "scaling",
        &Form::Word(&["never", "when_caused_by_living_non_player", "always"]),
    ),
    req("exhaustion", &NUMBER),
    opt(
        "effects",
        &Form::Word(&[
            "hurt", "thorns", "drowning", "burning", "poking", "freezing",
        ]),
    ),
    opt(
        "death_message_type",
        &Form::Word(&["default", "fall_variants", "intentional_game_design"]),
    ),
];
static INSTRUMENT: [Field; 5] = [
    req("sound_event", &SOUND),
    req("use_duration", &Form::Num(0.0, f64::MAX)),
    req("range", &POSITIVE),
    opt("durability_damage", &NOT_NEGATIVE),
    req("description", &TEXT),
];
static JUKEBOX_SONG: [Field; 4] = [
    req("sound_event", &SOUND),
    req("description", &TEXT),
    req("length_in_seconds", &POSITIVE),
    req("comparator_output", &Form::Int(0, 15)),
];
static PAINTING_VARIANT: [Field; 5] = [
    req("width", &SIZE),
    req("height", &SIZE),
    req("asset_id", &IDENTIFIER),
    opt("title", &TEXT),
    opt("author", &TEXT),
];
static TRIM_MATERIAL: [Field; 2] = [req("palette_id", &IDENTIFIER), req("description", &TEXT)];
static TRIM_PATTERN: [Field; 3] = [
    req("asset_id", &IDENTIFIER),
    req("description", &TEXT),
    opt("decal", &Form::Bool),
];

/// The form of an entry of `registry`.
pub(crate) fn of(registry: &str) -> Option<Form> {
    Some(match registry {
        "banner_pattern" => Form::Object(&BANNER_PATTERN),
        "damage_type" => Form::Object(&DAMAGE_TYPE),
        "enchantment" => Form::Object(&enchantment::ENCHANTMENT),
        "instrument" => Form::Object(&INSTRUMENT),
        "jukebox_song" => Form::Object(&JUKEBOX_SONG),
        "painting_variant" => Form::Object(&PAINTING_VARIANT),
        "trim_material" => Form::Object(&TRIM_MATERIAL),
        "trim_pattern" => Form::Object(&TRIM_PATTERN),
        "worldgen/biome" => Form::Object(&biome::BIOME),
        _ => return None,
    })
}
