//! The environment attributes of a biome. The client gets the synced ones only, so only those
//! are checked. The others are taken by name and not sent.

use serde_json::Value;

use super::shared::{BOOL, NUMBER, PARTICLE, RGB, SOUND, UNIT, argb};
use crate::form::{Check, Field, Form, once, opt, req};
use crate::full;

/// What the value of an attribute is, which also says what may change it.
#[derive(Clone, Copy)]
enum Kind {
    Float,
    Distance,
    Fraction,
    Rgb,
    Argb,
    Bool,
    MoonPhase,
    Particle,
    Particles,
    Music,
    Ambient,
}

/// The attributes that clients are sent and that a biome can set.
const SYNCED: [(&str, Kind); 33] = [
    ("visual/fog_color", Kind::Rgb),
    ("visual/fog_start_distance", Kind::Float),
    ("visual/fog_end_distance", Kind::Distance),
    ("visual/sky_fog_end_distance", Kind::Distance),
    ("visual/cloud_fog_end_distance", Kind::Distance),
    ("visual/water_fog_color", Kind::Rgb),
    ("visual/water_fog_start_distance", Kind::Float),
    ("visual/water_fog_end_distance", Kind::Distance),
    ("visual/sky_color", Kind::Rgb),
    ("visual/sunrise_sunset_color", Kind::Argb),
    ("visual/cloud_color", Kind::Argb),
    ("visual/cloud_height", Kind::Float),
    ("visual/sun_angle", Kind::Float),
    ("visual/moon_angle", Kind::Float),
    ("visual/star_angle", Kind::Float),
    ("visual/moon_phase", Kind::MoonPhase),
    ("visual/star_brightness", Kind::Fraction),
    ("visual/has_sky_occluder", Kind::Bool),
    ("visual/block_light_tint", Kind::Rgb),
    ("visual/sky_light_color", Kind::Rgb),
    ("visual/sky_light_factor", Kind::Fraction),
    ("visual/night_vision_color", Kind::Rgb),
    ("visual/ambient_light_color", Kind::Rgb),
    ("visual/default_dripstone_particle", Kind::Particle),
    ("visual/ambient_particles", Kind::Particles),
    ("audio/background_music", Kind::Music),
    ("audio/music_volume", Kind::Fraction),
    ("audio/ambient_sounds", Kind::Ambient),
    ("audio/firefly_bush_sounds", Kind::Bool),
    ("gameplay/water_evaporates", Kind::Bool),
    ("gameplay/piglins_zombify", Kind::Bool),
    ("gameplay/creaking_active", Kind::Bool),
    ("gameplay/snow_golem_melts", Kind::Bool),
];

/// The attributes that only the server reads.
const SERVER: [&str; 17] = [
    "gameplay/can_start_raid",
    "gameplay/bed_rule",
    "gameplay/straw_bed_rule",
    "gameplay/respawn_anchor_works",
    "gameplay/nether_portal_spawns_piglin",
    "gameplay/increased_fire_burnout",
    "gameplay/eyeblossom_open",
    "gameplay/turtle_egg_hatch_chance",
    "gameplay/surface_slime_spawn_chance",
    "gameplay/cat_waking_up_gift_chance",
    "gameplay/bees_stay_in_hive",
    "gameplay/monsters_burn",
    "gameplay/can_pillager_patrol_spawn",
    "gameplay/natural_mob_spawns",
    "gameplay/creature_world_gen_spawn_probability",
    "gameplay/villager_activity",
    "gameplay/baby_villager_activity",
];

fn kind(name: &str) -> Option<Kind> {
    let name = full(name);
    let short = name.strip_prefix("minecraft:")?;
    SYNCED.iter().find(|(n, _)| *n == short).map(|(_, k)| *k)
}

/// Whether the client is sent the attribute.
pub(super) fn synced(name: &str) -> bool {
    kind(name).is_some()
}

static MUSIC: [Field; 4] = [
    req("sound", &SOUND),
    req("min_delay", &Form::Int(0, i32::MAX as i64)),
    req("max_delay", &Form::Int(0, i32::MAX as i64)),
    opt("replace_current_music", &BOOL),
];
const MUSIC_FORM: Form = Form::Object(&MUSIC);
static BACKGROUND: [Field; 3] = [
    opt("default", &MUSIC_FORM),
    opt("creative", &MUSIC_FORM),
    opt("underwater", &MUSIC_FORM),
];
static MOOD: [Field; 4] = [
    req("sound", &SOUND),
    req("tick_delay", &super::shared::ANY_INT),
    req("block_search_extent", &super::shared::ANY_INT),
    req("offset", &NUMBER),
];
static ADDITION: [Field; 2] = [req("sound", &SOUND), req("tick_chance", &NUMBER)];
const ADDITION_FORM: Form = Form::Object(&ADDITION);
static AMBIENT: [Field; 3] = [
    opt("loop", &SOUND),
    opt("mood", &Form::Object(&MOOD)),
    opt(
        "additions",
        &Form::Either(&[&ADDITION_FORM, &Form::List(&ADDITION_FORM)]),
    ),
];
static PARTICLE_ENTRY: [Field; 2] = [req("particle", &PARTICLE), req("probability", &UNIT)];
const PARTICLE_FORM: Form = Form::Object(&PARTICLE_ENTRY);
static BLEND: [Field; 2] = [req("value", &NUMBER), opt("alpha", &UNIT)];
const BLEND_FORM: Form = Form::Object(&BLEND);
static GRAY: [Field; 2] = [req("brightness", &UNIT), req("factor", &UNIT)];

/// A value that an attribute of `kind` can have.
fn form(kind: Kind) -> Form {
    match kind {
        Kind::Float => NUMBER,
        Kind::Distance => Form::Num(0.0, f64::MAX),
        Kind::Fraction => UNIT,
        Kind::Rgb => RGB,
        Kind::Argb => Form::Custom(argb),
        Kind::Bool => BOOL,
        Kind::MoonPhase => Form::Word(&[
            "full_moon",
            "waning_gibbous",
            "third_quarter",
            "waning_crescent",
            "new_moon",
            "waxing_crescent",
            "first_quarter",
            "waxing_gibbous",
        ]),
        Kind::Particle => PARTICLE,
        Kind::Particles => Form::List(&PARTICLE_FORM),
        Kind::Music => Form::Object(&BACKGROUND),
        Kind::Ambient => Form::Object(&AMBIENT),
    }
}

/// Checks the argument of the modifier `name` of an attribute of `kind`.
fn argument(kind: Kind, name: &str, value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let form = match (kind, name) {
        (_, "override") | (Kind::Particles, "append") => form(kind),
        (Kind::Float | Kind::Distance | Kind::Fraction, "alpha_blend") => {
            Form::Either(&[&NUMBER, &BLEND_FORM])
        }
        (
            Kind::Float | Kind::Distance | Kind::Fraction,
            "add" | "subtract" | "multiply" | "minimum" | "maximum",
        ) => NUMBER,
        (Kind::Rgb, "add" | "subtract" | "multiply") => RGB,
        (Kind::Rgb, "alpha_blend") => Form::Custom(argb),
        (Kind::Rgb | Kind::Argb, "blend_to_gray") => Form::Object(&GRAY),
        (Kind::Bool, "and" | "nand" | "or" | "nor" | "xor" | "xnor") => BOOL,
        _ => return Err(format!("Orewyn does not check the modifier `{name}` here")),
    };
    check.value(&form, value)
}

fn entry(kind: Kind, value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let Some(modifier) = value.get("modifier") else {
        return check.value(&form(kind), value);
    };
    let name = modifier.as_str().ok_or("`modifier` is no string")?;
    let others = value.as_object().is_some_and(|m| m.len() > 2);
    let given = value.get("argument").filter(|_| !others);
    let given = given.ok_or("expected `modifier` and `argument`")?;
    argument(kind, name, given, check)
}

fn attributes(value: &Value, check: &mut Check<'_>) -> Result<(), String> {
    let map = value.as_object().ok_or("expected an object")?;
    once(map)?;
    for (name, value) in map {
        if let Some(kind) = kind(name) {
            entry(kind, value, check).map_err(|e| format!("{name}: {e}"))?;
            continue;
        }
        let full = full(name);
        let short = full.strip_prefix("minecraft:").unwrap_or_default();
        if !SERVER.contains(&short) {
            return Err(format!("there is no attribute `{full}` for a biome"));
        }
    }
    Ok(())
}

pub(super) const ATTRIBUTES: Form = Form::Custom(attributes);
